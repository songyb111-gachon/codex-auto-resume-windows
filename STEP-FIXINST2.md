# Setup and notification area, v0.6.29

This work covers the numbered cases in rev-setup-tray. Paths below are relative to
src/rust/crates. The tests run on scratch files, offscreen layouts, test launchers
and event queues. They never install the product or show a menu on the desktop.

## Setup

| Case | Behaviour and test | Failure with the previous decision |
| --- | --- | --- |
| 1, 16 | car-installer/src/remove.rs, copied_entry_uses_windows_temp_and_the_installed_script. Compare existing paths by Windows' canonical spelling. Check the ordinary directory, its direct parent and expanded leaf. Use the TEMP spelling again for PowerShell cleanup. Exercise the entire copied-script decision with the actual Windows temp directory, a trailing separator, lower case, the verbatim path and GetShortPathNameW. Exercise the kept script under Édition and édition. | The original parent test refused the direct child of TEMP. ASCII comparison separately rejected the same installed script. An 8.3 alias is only distinct on volumes that supply one. |
| 3 | car-installer/src/flow.rs and look.rs, kept_sign_in_records. Read the kept off word in UTF-8 with and without BOM, and marked UTF-16 LE and BE. | The UTF-16 case omitted -SkipStartup. |
| 11 | Same reader, kept_edition_records. The advanced note and the advanced state must both exist. Keep the ordinary-file and 64-byte checks. | UTF-16 advanced lost the saved-choice indication. |
| 2 | car-installer/src/view.rs and native.rs, cancel_request_cannot_toggle_purge. Publish the page and action together, resolve them again at delivery, and map focus and parents consistently. | Maintain Cancel and Confirm Purge shared the same tree slot. The queued key still resolved on Confirm. |
| 4 | car-installer/src/input.rs, notes_enter_never_answers. Read-only notes and logs get Enter without invoking Forward. | Enter in the update text sent Answer(true). |
| 12 | car-installer/src/language.rs and input.rs, language_tab_commits_and_moves. Tab and Shift+Tab commit the highlight and traverse from the picker. | The highlighted language was discarded. |
| 15 | car-installer/src/install.rs and remove.rs, uninstall_logs_the_launch_refusal. Relay the OS error to the existing log and keep exit -1. Match Win32Exception.Message without Rust's error-number suffix and final period. | Injecting Windows error 5 produced no log line. A second check caught the extra suffix. |

The question-related changes are the stale UI Automation request guard and the
read-only editor Enter guard. No confirmation defaults, text or dialog code changed.

## Tray

| Case | Behaviour and test | Failure with the previous decision |
| --- | --- | --- |
| 5 | car-tray/src/surfaces.rs and popup/window.rs, failure_seen_requires_a_presented_frame and delayed_layer_failure_disables_the_popup. Wait for a successful visible frame, retain the plain-window retry, and retire a broken popup so double-click can open Dashboard. | Scheduling alone acknowledged the failure. A simulated CreateWindowExW failure left the popup available. |
| 6 | car-tray/src/popup/input.rs and window.rs, a_completed_read_without_status_withdraws_rows_and_switch. Distinguish a completed null view from a missing reply. Invalidate the painted targets and row menu. | There was no replacement display model and a first opening could not proceed. |
| 7 | car-tray/src/card.rs and cards.rs, queued_click_survives_replacement_or_overflow_once. Track receipt of a click independently of retirement. | A queued release on the outgoing card was lost on both replacement and overflow. |
| 8 | car-tray/src/surfaces.rs, second_right_click_delivers_the_first_menus_release. Take a pending command before replacing the menu and its paused state. | The second right-click discarded Chosen(2). |
| 9 | car-tray/src/menu_window.rs, surfaces.rs, popup/window.rs and car-platform/src/ui/tray/native.rs, modal_tracking_leaves_the_host_free_to_deliver_and_close. The native fallback owns its hidden window on a tracking thread. Return the selection through the host wake queue and cancel tracking on drop. | Synchronous tracking held the caller until the stand-in timed out. |
| 10 | car-tray/src/log.rs, stalled_file_writer_does_not_block_a_second_log_or_flush. Release the lock for fallback I/O, include in-flight work in the bounded wait and queue the timeout tail. | A stalled file writer detained the next write and flush for the whole six-second stall. |
| 13 | car-ui/src/menu.rs, mnemonic_cancels_the_previous_hover in car-tray. Cancel the hover deadline on explicit choice. | After P chose the second submenu the expired hover reopened the first. |
| 14 | car-tray/src/wire.rs and surfaces.rs, each_notice_in_a_burst_gets_a_frame. Give each admitted notice a painting pass before the next admission. | With reduced motion, the first of four completions reported shown=false. |

## Additional cases

* car-platform/src/spawn/install.rs, lone_percent_in_temp_is_literal. Reject paired
  expansion names before asking for a claim. The previous rule rejected even a
  single literal percent in a quoted path. The test inspects the command line.
* car-installer/src/install.rs and car-platform/src/setup.rs,
  refused_after_answers_returns_only_this_claim. A scoped claim covers early return,
  failed launch and a refused installation. Compare and release the token on the
  same exclusive handle, leaving a replacement token, a live installation and
  the persistent home marker alone. The old launch refusal left the token file.
* car-tray/src/start.rs, home_prefix_keeps_all_watcher_forms. Strip the optional
  home for validation only. Previously --home PATH alone and the supervised child
  with that prefix were rejected. Unknown commands still return 2.
* car-installer/src/look.rs, interrupted_removal_keeps_sign_in_off_but_pending_install_wins.
  A current pending installation takes priority, then an ordinary removal note
  makes leftover app files a kept-data reinstall. The old flow said upgrade
  and omitted the sign-in choice.

The C# SetupWindow.FlowFor and InstallerFlow would need the same removal-note
precedence before deciding upgrade and maintenance. In install.ps1 the existing
removal check already sets upgrade false. For an older window that skipped the
question, the script would need to distinguish an explicit sign-in answer from
the blanket SIGN_IN_ANSWERED flag before bypassing Get-SignInLeft. That distinction
needs cooperation from the sender to preserve an explicit opt-in. C# and PowerShell
are unchanged.

## Files at the PowerShell boundary

PS means src/setup/rust/install.ps1. Bootstrap means scripts/bootstrap.ps1.
The marked UTF-16 fixtures exercise ReadAllText compatibility. Neither current
kept-word writer emits UTF-16.

| File | Writer and encoding | Reader |
| --- | --- | --- |
| config/sign-in-left.txt | PS Save-SignInLeft, WriteAllText, UTF-8 without BOM and CRLF | car-installer look::facts and Facts::kept, C# InstallerFlow.SignInLeftAt, PS Get-SignInLeft |
| config/edition-left.txt | car-bin cli::note_edition_left, UTF-8 without BOM and CRLF | Same Rust reader, C# AdvancedChoicesLeftAt and PS leftBy |
| .codex-auto-resume-installing | PS Save-PendingInstall, ASCII without a newline | car-installer look::facts and Flow::setup, PS and Bootstrap Get-PendingInstall |
| app/.codex-auto-resume-installing | PS Set-InstallTag, empty | Presence only in the same pending decision |
| .codex-auto-resume-removing | PS Write-RemovalFile, ASCII and CRLF | Ordinary file presence in car-installer look::facts and PS |
| .setup-claim | car-bin answers::claim, 32 ASCII hex digits, no newline | PS ReadAllText and the setup refusal cleanup |
| config/reopen-after-update-PID.txt | car-window app/update.rs, UTF-8 without BOM, ASCII argument vocabulary | PS Get-Content -Raw, freshness and argument checks before reopening |
| config/update-unsaved-PID.txt | Same Dashboard writer, ASCII unsaved | PS checks presence and freshness only |

The package manifest app/.codex-plugin/plugin.json and docs/CHANGELOG[.locale].md
are copied package bytes. The manifest is UTF-8, read by look::version, Dashboard
app/preferences.rs, PS and Bootstrap. The notes are UTF-8, read by the archive
and Dashboard maintenance/notes.rs. config/settings.json is core-written UTF-8.
Dashboard preferences and the installer appearance require unmarked JSON.
The installer also accepts a UTF-8 BOM for the language. The journal JSON
(PS Set-Content UTF8), pick JSON (Bootstrap WriteAllText UTF-8) and relay
output.txt/code.txt are internal to the scripts. The two windows do not parse
them. Progress and -Answers use pipes. No Dashboard reader needed a change.

## Proof

* With the tests in place I temporarily reinstated the old decisions at the
  new test seams. The filtered run failed 21 cases, including separate path
  and Unicode tests and two delayed-presentation checks. I restored the edited
  files from memory and reran the filter. All 21 and an extra cancellation
  check passed. No frozen test or existing expectation was weakened.
* car-ui's four menu tests and six car-platform tests covering the batch plan,
  popup hit routing, tray identity, placement and input passed. The new
  launcher tests use inert files and injected responses. The native tracking
  test blocks a stand-in on a channel. It does not exercise the Windows
  foreground, menu dismissal or screen-reader APIs on a live desktop.
* D:/car-v0629-ref/installer/against.py compared 18 sets and 154 frames.
  3,606,093 of 124,740,000 pixels differed from C# (W4A-2 recorded 3,608,145).
  window_jobs compare --pass 100 counted 1,820 in both runs.
* D:/car-v0629-ref/surfaces.py compared all 168 offscreen cases. No plan
  or size differences were reported. The popup and tip figures match W3B.
  Card differences fell by two. The card pass deferred the unused popup
  renderer so only one renderer ran at a time. Temporary outputs were scoped
  to this worktree's target directory.

| Surface | Cases | Different pixels | Over 16 | Largest |
| --- | ---: | ---: | ---: | ---: |
| Popup | 70 | 2,875,287 | 280,300 | 155 |
| Tip | 84 | 941,065 | 88,260 | 112 |
| Card | 14 | 341,606 | 22,972 | 122 |

## Final checks

* cargo test --locked -j 2 -p car-installer -p car-tray passed 134 tests
  (68 installer and 66 tray), with no ignored tests. The final tests also
  exercise the real reduced-motion alpha and a different 32-digit claim.
* The standard workspace passed cargo fmt --all -- --check and cargo clippy
  --locked -j 2 --workspace --all-targets -- -D warnings. The four touched
  crates also passed Clippy with car-installer/render-job enabled.
* src/advanced/rust passed cargo check --locked --all-targets -j 2.
  check_groundwork.py passed for 21 standard and six advanced crates.
* test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and
  test_repeat_coverage passed 86 tests. The first run identified the indirect
  menu worker closure and two missing worker entries. The worker now catches
  inside its entry point. tests/data/repeat_coverage.json records the lifetime
  of the one-shot native menu and the shutdown-only tail writer. The report
  counts 273 covered, 88 excluded and no unclassified items.
* No watcher or wire response changed. No real home, sign-in setting, package,
  installed executable or screen capture was used for verification.
