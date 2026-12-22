# Installation and removal checks

These are the installation changes approved on 2026-12-22. The Python test names below are in
`tests/test_bughunt_install.py`. `BoundaryRetries` stops the installer between steps without running its
cleanup. It uses the scratch registry and watcher of `test_rust_install`, with a stand-in for the advanced
edition's disarm operation. This checks what setup is asked to do. It does not test the live Windows shell.

## Installation

The install mutex covers reading and writing the record. After the home has been claimed and a previous
copy journal reconciled, the installer records the original edition or first install, watcher, sign-in choice
and original version before stopping or replacing anything. The copy journal still protects the trees.
The root record survives the copy and setup. A confirmed rollback to the previous Python installation also completes the record. A tag in each app tree distinguishes it from a replacement by
an older installer. A complete untagged tree takes precedence over a stale record. A tag without the root
record has no effect. An older installer itself cannot interpret an interrupted run.

* INST-1 · `FirstInstallRunAgain` and `BoundaryRetries`. The bootstrap, setup window and installer recognize
  an unfinished first installation. The new run requests plain setup.
  - If your first installation stops, run setup again to finish it and start the watcher.
  - 처음 설치하다가 중단되면 설치 프로그램을 다시 실행해 설치를 마치고 워처를 시작할 수 있습니다.
* INST-2 · `FirstInstallHalfCopied`. On a failed first copy, remove the newly created program trees and report
  the failure without claiming a previous installation was restored.
  - A failed first copy no longer leaves a partial program that looks like another edition.
  - 처음 설치할 때 복사가 실패해도 일부만 복사된 파일 때문에 다른 판이 설치된 것으로 표시되지 않습니다.
* INST-3 · `UpdateRunAgain` and `BoundaryRetries`. Carry the original running status across attempts.
  - Finishing an interrupted update restarts the watcher it stopped, even if sign-in startup is off.
  - 로그인할 때 자동 시작을 꺼 두었어도 중단된 업데이트를 마치면 업데이트가 멈춘 워처가 다시 실행됩니다.
* INST-4 · `EditionChangeRunAgain` and `BoundaryRetries`. Pass the original edition to setup again, including
  entry into the advanced edition over kept data.
  - When you finish switching to the advanced edition, all advanced features start off.
  - 고급판으로 전환하다 중단된 뒤 설치를 마쳐도 모든 고급 기능은 꺼진 상태로 시작합니다.

## Removal

* INST-6 · `rust/crates/car-config/tests/bughunt_install.rs`. Match configuration files from the writers,
  including schema-numbered UTC backups. Reject lookalikes, links and paths outside the owned folder.
  - Removing settings and recovery history from Codex also removes the app's backups of that history.
  - Codex에서 설정과 복구 기록을 삭제하면 앱이 만든 복구 기록 백업도 삭제됩니다.
* INST-8 · `UninstallRunAgain`. Keep the first uninstall's sign-in note until setup succeeds.
  - Retrying removal keeps your Windows sign-in choice for the next setup window.
  - 제거를 다시 실행해도 다음 설치 창에 이전 Windows 로그인 시 자동 시작 선택이 그대로 표시됩니다.
* INST-9 · `UninstallStoppedByAHeldFile`. Check delete sharing and keep the window with the script and verifier.
  - If a file is in use, close it and retry removal from Windows Settings > Apps.
  - 사용 중인 파일을 닫은 뒤 Windows 설정 > 앱에서 제거를 다시 실행할 수 있습니다.
* INST-10 · `UninstallAfterACutOffCopy`. Use the archive core when both installed trees are aside.
  - Removing an interrupted update clears the sign-in entry and link handler too.
  - 업데이트 도중 중단된 프로그램을 제거하면 로그인 시 자동 시작과 링크 처리기 등록도 해제됩니다.
* INST-5 · `PurgeAfterACutOffMigration`. Remove the two named migration copies at the installation root.
  - Removal also clears copies of the window and icon left by an interrupted migration.
  - 이전 설치에서 옮겨 오다 중단되면서 남은 창 실행 파일과 아이콘 사본도 제거됩니다.

## Version selection and paths

* INST-7 · `PickRefusedAfterItsConversion`. When a watcher may be using the converted state, report the
  conversion and backup instead of overwriting an open database.
  - If installing another version stops after conversion, the installer tells you where the original copy is.
  - 다른 버전 설치가 변환 후 중단되면 변환 전 사본이 있는 위치를 알려 줍니다.
* INST-11 · `HomeWithABracket`. Handle a missing literal component returned as null in Windows PowerShell.
  - You can install in a folder whose name contains square brackets.
  - 이름에 대괄호가 들어 있는 폴더에도 설치할 수 있습니다.

The five unconfirmed reports stay in the hunt notes at aa4a190d2. In particular, a silent reinstall over
kept data still uses its existing sign-in default.

## Reference and verification

`tests/rustdiff/diffs_install_retry.py` compares seven installer decisions and eight configuration names
with v0.6.26. The new entries in `tests/rustdiff/intended.json` were taken from both sides with the
system reference Python. The two tests passed again with collection disabled. The external audit is
outside this worktree. The main session needs to append this exact line under “Intended differences the
maintainer accepted” in `AUDIT-v0628.md` before running the local source-text check.

> 2026-12-22, inst: retries retain the original installation, edition and watcher, failed first copies are cleared, uninstall keeps the retry program and unregisters through the archive, purge includes owned config backups and caches, and literal brackets work (INST-1 to 4, 6, 9 to 11).

No live registry, real sign-in, window, download or actual installation was tested. PowerShell on this
machine refuses the CIM process inventory. The setup window's first page was checked by invoking the compiled
flow decision with scratch records, without opening a window.
The following checks need the main session's environment.

* `test_setup.HandOffTests.test_a_folder_that_is_already_there_is_refused_a_junction_too` failed at
  junction creation with access denied.
* `test_upgrade_handover.DashboardAfterUpdateTests.test_the_dashboard_opened_again_holds_none_of_the_installers_handles`
  could not start its stand-in program.
* `test_edition_installer.EditionChangeTests` could not query CIM in
  `test_a_move_to_the_advanced_edition_tells_setup_where_it_came_from`,
  `test_a_move_to_the_standard_edition_leaves_no_advanced_code`,
  `test_the_same_edition_is_an_ordinary_upgrade` (both editions) and
  `test_the_same_edition_reinstalled_over_its_kept_state_keeps_its_choices`.
* `test_korean.MappingTests.test_every_human_facing_document_is_classified` found the existing
  `tests/rustdiff/baseline/T0-BASELINE.md` unclassified. The guide's freshness check passed.

The Rust workspace checks passed for car-config (format, all-target Clippy with warnings denied, nine tests).
The installer fixtures were built from inside each Rust workspace for static CRT linkage, with optimization
and LTO off to fit this shared machine. No release archive was produced. The source checks in
`test_rust_install.InstallerShapeTests` and both uninstall wording checks passed.
The standard installer tests (88) and the two still-running checks passed.

The direct run of `test_bughunt_install.BoundaryRetries.test_retry_at_each_boundary` stopped at the first CIM
query (first installation, record boundary, fail-fast). Under `test_rust_install.InstallerProofs` the six
direct failures were:

- `test_the_standard_edition_updates_from_v0626_repairs_and_goes_back`
- `test_the_advanced_edition_updates_from_v0626_repairs_and_goes_back`
- `test_a_migration_whose_setup_fails_puts_the_python_version_back`
- `test_another_edition_is_refused_with_14_and_nothing_changes`
- `test_the_setup_program_installs_what_it_is_handed_and_refuses_another_edition`
- `test_an_uninstall_keeps_the_data_and_a_purge_takes_it`

For a second check, the process list was supplied from the scratch watcher's own start and stop log in
memory. All individual defect reproductions passed across these filtered runs. The copy boundary passed
for all three routes. After the final removal-order and rollback changes the held-file retry, the
uninstall with the trees aside and the failed Python migration's put-back all passed again with the same
stand-in. The other boundary rows still need a full run with CIM. The doubles model enabling
and entering the edition by the setup arguments and an armed-row fixture. They do not run the real core's
setup. The release lanes, advanced suite, full differential suite and live desktop checks were not run.
