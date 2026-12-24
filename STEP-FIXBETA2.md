# Beta.2 review follow-up

## A · Finding 2 · Split conversations

When an earlier rollout returned, its insertion moved an existing failure by one
SPAN. The reader reported progress even though the person had done nothing.
The format-1 list in config/split-chains.json supplies both orders on upgrade.
The optional places table keeps each allocated slot and the sortable date of
each known file. The chain stays chronological, while new parts get unused
slots. Progress locates the recorded slot before choosing later parts.

The original revb2_split_place case reproduced the moved ordinal before the
change. All three Rust cases passed, including two predecessors in either order,
a legacy list, fresh readers and a genuinely later turn. The former current
file disappearing before an earlier one returns also failed before the reader
started remembering the current file’s date.
SplitDiff checks progress against v0.6.26. No live upgrade or recovery was run.
Two consumers outside the permitted files still need review. In source/queue.rs,
later_turns sorts the selected rows by numeric ordinal, so several later parts
can be returned in allocation order. The advanced codex/turns.rs reader
calculates its own positions from the chronological list.

- A waiting recovery stays pending when an earlier file of the same conversation returns.
- 같은 대화의 앞부분 파일이 다시 나타나도 대기 중인 복구가 유지됩니다.

## D · Finding 6 · Diagnostic paths

The redactors missed native NT prefixes and could expose the rest of a path
after a space. Both readers now send those prefixes through the existing path
scanner. A closing quote or a clear error delimiter preserves the following
message. Ambiguous unquoted text can still be hidden with the path.

Ten shared cases in tests/data/redaction_table.json cover quotes, an apostrophe,
two paths, local and UNC paths, and trailing errors. The Rust diagnostics tests
and test_diagnostics_redaction passed. NativePathDiff compares a real bundle
line with the tag under the existing CTL-02/03 decision. No personal logs were used.

- Diagnostics hides Windows NT paths with spaces and keeps clearly separated error messages readable.
- 진단 파일에서 공백이 있는 Windows NT 경로는 끝까지 가리고 경로와 구분되는 오류 메시지는 그대로 보여 줍니다.

## E · Fleet journal

take_up discarded the pass and advanced its notification state before the
writes succeeded. A refusal could suppress an ignored-files notice for an hour.
It now retains the pass until all writes succeed and acknowledges each journal
line separately. Repeating the stamps is safe. Pending retries live in memory.

The fleet unit tests passed. FleetDiff forces a SQLite abort on each journal
line in turn and checks the next tick for omissions and duplicates. No live
share, process restart during a retry or long soak was tested.

- The advanced edition retries missing fleet journal entries without repeating entries already saved.
- 고급판은 여러 PC의 상태를 기록할 때 이미 저장한 항목은 중복해서 쓰지 않고 누락된 항목만 다시 기록합니다.

## C · Finding 5 · Uninstaller ownership

A matching filename alone let setup take over a personal uninstall\install.ps1.
The core and installer check for an ordinary directory and files with either
known installer header. An uninstaller filename alone no longer establishes
an installation. A matching header identifies the installer by convention only.

The claim unit tests, setup_refusals, ClaimDiff and the Windows PowerShell
SomebodysUninstallFolder test passed. The latter verifies refusal, the named
path and unchanged bytes even with a root marker. No real install was used.

- Setup names a personal uninstall\install.ps1 and stops before overwriting it.
- 설치 프로그램은 사용자가 만든 uninstall\install.ps1의 경로를 알리고 파일을 덮어쓰기 전에 멈춥니다.

## B · Finding 3 · Interrupted removal

An app folder left after removal stopped made setup preserve the already
removed sign-in entry and stopped watcher as if this were an update. A removal
note now selects the kept-data reinstall path unless an installation is already
pending. The two guides describe this behavior.

InstallerShapeTests passed. A scratch Windows PowerShell check ran the script's
actual decision and argument blocks with an app remnant and a removal note.
Both editions yielded setup for on and setup --no-startup for off. This checks
the arguments only. Get-CimInstance was denied on the first full setup. The
main session needs to run these cases with the repository doubles.

- test_revb2_review.UninstallThenInstall.test_after_a_held_file
- test_revb2_review.UninstallThenInstall.test_after_a_restart
- test_revb2_review.UninstallThenInstall.test_after_a_restart_advanced
- test_revb2_review.UninstallThenInstall.test_silent_keeps_sign_in_off_after_a_held_file
- test_rev_install.SignInChoice.test_a_reinstall_over_kept_data_keeps_it_off_in_both_editions
- test_rev_install.SignInChoice.test_an_update_and_a_repair_leave_it_as_it_is

Reinstalling after an interrupted removal starts the watcher and restores your sign-in choice, including when silent setup finds it turned off.

제거가 도중에 멈춘 뒤 다시 설치하면 워처가 시작되고 로그인 시 실행 설정이 복원되며, 자동 설치에서도 꺼 둔 설정은 그대로 유지됩니다.

## Maintainer handoff

The behavioral comparisons are in tests/rustdiff/diffs_fixbeta2.py and
intended.json. LEDGER is reserved for tests tied to Python internals.
The following three source texts are proposals for the external AUDIT-v0628.md
section “Intended differences the maintainer accepted”. They need review and
matching entries before the local IntendedShape source check can pass.

- 2026-12-24, fixbeta2: A returning earlier part of a split conversation does not count as progress after a waiting turn.
- 2026-12-24, fixbeta2: The fleet journal retries a refused write without repeating a line already recorded.
- 2026-12-24, fixbeta2: The installer refuses a personal uninstall\install.ps1 and names it.
