# W4a · setup program and window, part two

This branch adds a Windows subsystem target named `car-setup-carrier` to `src/rust/crates/car-installer`. The name is deliberately distinct from the setup executable inside the archive. The C# carrier still ships. The Dashboard, packaging, shipped scripts, manifests and release archives have not changed. No crate was added. There is no release size budget.

## Ownership by C# source

| Source | Implemented here | Remaining boundary |
| --- | --- | --- |
| src/setup/window/Setup.cs | bin/car-setup-carrier.rs, carrier.rs, archive.rs, inflate.rs, folder.rs, install.rs and car-platform/src/setup.rs. Loader gate, config and argument checks, digest, ZIP, hooks, claims, pipes, log, deadlines and cleanup. | W4b supplies resources and checks PE startup and actual command execution. CLR loading, assembly embedding and System.IO.Compression fall away. |
| src/setup/window/SetupWindow.cs | live::setup, look, archive, Flow::setup. Installed and pending facts, version, edition, upgrade notes, choices, settings, language, scale and finish. | W4b builds car-words from the exact catalog revision in the ZIP. This port uses compiled catalogs even for an arbitrary test archive. WinForms initialization falls away. |
| src/gui/InstallerFlow.cs | Part one's tables, answers, progress and notices plus archive and installed-file observations, shortcut check and command. | Keep automatic update and pick permission decisions in the caller. Check the actual installation's shortcut and shell on Windows. |
| src/gui/InstallerWindow.cs | native, live, view, input, sheet, log and reveal use the shared clock, controls, frame, keyboard, UIA and menu. The 600 × 600 client grows to fit the largest sheet. | The main session must check HWND behavior under gui_lock. WinForms controls, native EDIT handle and timers fall away. |
| src/gui/SettingsRemove.cs | remove::run checks the script and direct temporary copy, waits for the parent, presents the uninstall or refusal, asks the kept script and arranges cleanup. | Dashboard dispatch, copied PE resources and integration with Apps and the registered commands. No registration here. |
| src/gui/SetupHandover.cs | handover::run, Flow::handover, lines::relay. Explicit end or code 1 on lost input, final handover record and success close. | Connect the Dashboard switch to the live bootstrap stream. |
| src/gui/SetupStart.cs | start::Start, look::accounts, lines::refusal. Per-run token, agreement, ordered switches, normal files only, held executable, sanitized environment, one launch and asynchronous exit. | Wire the Dashboard worker and keep the stricter pick rejection behavior described below. |
| src/gui/HostApp.cs | car-platform's existing host verdict, outside launch, peer lookup, pid and foreground helpers. | Verify the packaged-host and owner cases on the real desktop. |
| scripts/build/motion/InstallerRender.cs | The separate installer_job example drives the window offscreen. Logs, version gap, mirrored origin, link rounding, lamp phase and welcome wrapping were compared here. | W4b selects the example for make_install_motion.py. The C# picture shim and capture hooks stay out of the PE. |

## W4b handoff

* Compile the carrier for Windows x64 with the Windows subsystem, an asInvoker and longPathAware manifest, the version and edition information, icon group 1, reproducible link settings and `/DEPENDENTLOADFLAG:0x800`. That flag covers imports resolved before Rust main. The first application call restricts subsequent DLL loads and fails closed.
* Embed the **unaltered published ZIP** as one language-neutral RT_RCDATA resource 101. Pass the archive basename, decimal byte length and lowercase hex SHA-256 at compile time through `CAR_SETUP_ARCHIVE_NAME`, `CAR_SETUP_ARCHIVE_LENGTH` and `CAR_SETUP_ARCHIVE_SHA256`. The only read seam is `Carried::embedded` with `car_platform::setup::archive_resource`. No runtime environment override. Missing data or a mismatch means 43.
* A resource is mapped by the loader and has a precise length independent of alignment or signing. It needs no search through arbitrary bytes at EOF. A reader can recover the exact ZIP by type and ID. Use deterministic resource order and timestamps, avoid absolute input paths, rebuild twice and compare bytes. Recheck the digest, bad resource, loaded modules, planted system DLLs and elevation with the linked artifact. The CLR-specific module names no longer apply.
* The ZIP reader uses the release format, single disk ZIP32, UTF-8 or ASCII names, stored or raw DEFLATE, local and central agreement including data descriptors, no overlapping local records, and CRC-32. It rejects the ZIP64 sentinel and 65,535 entries. The PE resource length is a DWORD. These are format boundaries, independent of the abolished size budget. Changing the writer to ZIP64 would need a matching reader.
* The checked slice is immutable. One file at a time is borrowed or inflated with an output ceiling from its directory entry. The decoder validates the code trees, repeats, prior distance, stored lengths, exact output and end of input. Archive paths are slash-separated with the original 400 UTF-16 unit limit. Reject empty or relative components, device names, streams and reparse points. Open each directory without delete sharing and create each file exclusively.
* The two hooks run through the same verification and unpack. Neither asks for a claim nor starts a script. The module list is UTF-8 JSON. The console stop messages use the console code page or ANSI and CRLF. The silent script's stdout and stderr are independent byte streams. Window streams split CR, LF and CRLF, even around fragmented UTF-8, and only non-count lines go to CodexAutoResume-Setup.log.
* Setup.cs and src/setup/rust/install.ps1 agree on **three** claim values, CLAIMED_HOME, CLAIMED_CORE and CLAIMED_TOKEN. A complete four-line reply to the carried program's `-Answers` supplies them. A blocked file or Windows start refusal stops the run. Missing, timed-out and malformed answers carry no inherited claim. Uninstall asks nothing. The two separate window flags request progress and mark the sign-in question answered.
* Verify silent script codes 0, 1 and 14, the stops 40–46 and interactive cancellation 47, redirects, inherited handles, long working directories, late script exit, log failures and console close with an inert recorder. Use the real junction case on a host that permits it. Local junction creation returned Windows error 5. This run tested attribute rejection, a pre-existing subtree, a taken name, an attempted rename of the held root and actual long descendants. READ_ATTRIBUTES alone did not block a rename here, so the handle also requests LIST_DIRECTORY.
* Shared additions are car-platform/src/setup.rs, spawn/install.rs, ui/installer.rs, car-ui/src/edit/installer.rs and light/installer.rs. Existing files register them, pass the installer window kind through the class and style decisions, share the shell call and route the batch command through Spawn. The long-file pin follows the smaller spawn.rs. check_groundwork.py permits exactly the installer edition marker beside the existing core lookup. Recheck that marker in the W4b standard binary audit. repeat_coverage.json names the one-shot workers.

## Dashboard handoff

The current car-window has no dependency on car-installer. A move restricted to versions/setup.rs and versions/progress.rs cannot add the dependency, lock and structure graph or connect app.rs. No car-window file was edited.

1. Add the dependency, rank, graph and lock edge. In car-window/src/app.rs dispatch `Start::Uninstall { root, parent }` to `car_installer::remove::run(&root, parent)` and `Start::Progress(kind)` to `car_installer::handover::run(&kind)` before requiring the installed core. The first string for an original uninstall is the kept script. For the copy it is the installation home.
2. In versions/setup.rs use start::Start in place of Gate's token, program, agreement, start, stop and exit wait. Use look::accounts and lines::refusal. Keep the bootstrap pipe writer and request flags on the Dashboard side. Provide the token to the bootstrap, pass the suffix of start::LINE to start and forward answers on the same pipe. A Windows refusal is final. The C# response to an invalid plan is no. Preserve the Dashboard's stricter refused response for invalid picks when integrating, including its explicit requested-edition check.
3. In versions/progress.rs replace the milestone table, count parser, step list, bar, notices, log, finish and close handling with progress::{counted, Progress}, lines::{blocked_file, Notices}, Flow::update and live::present with the owner. Keep the version list, existing result text and policy in car-window. Bridge versions/runner.rs output to Updates::line, Updates::ask and the worker's returned code. The main loop owns the modal owner and dashboard reopen policy.
4. Exercise startup, first frame, notice dismissal, owner minimize and shutdown, manual and external close, handoff to the other window, focus, input and UIA, foreground, DPI changes, taskbar icons, shortcut and Dashboard launch under gui_lock. Check both exits and process lifetime. The UI tests ignored locally are device (1), edge (9), host_window (1), ime (2), taskbar (2), tray (3) and window (20).

## Verification in the guarded worktree

| Command or check | Observed result |
| --- | --- |
| `cargo test --locked -j 2 -p car-installer` with the extra Python vectors | 58 passed, no ignored tests. Includes 41 library tests, the full layout audit, four contract, six flow, one input and five run tests. |
| `cargo test --locked -j 2 -p car-platform --features ui --lib -- ui::` | 117 passed. The 38 ignored window tests listed above still require gui_lock. |
| `cargo test --locked -j 2 -p car-ui --lib -- edit:: light::` | 41 passed including the drive prefix, blank and hyphen cases. |
| Debug carrier build, car-platform check without default features, Clippy on all targets of these three crates with UI and render-job enabled and warnings denied, `cargo fmt --all -- --check` | Passed. |
| `src/rust/tools/check_groundwork.py` and `python -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads test_repeat_coverage` | Groundwork and 86 tests passed. The structure reader initially cut out too much around a test-only field. Both real and recorded bytes now use the same callback. |
| Layout audit and image comparison | The first audit caught one missing pixel in a link's measured height. Only its paint rectangle rounds down now. The full clickable and accessible rectangle is retained. |

## Scope and evidence

The flow expectations are transcribed from C# and its tests. Refusal sentences also use tests/data/start_refusals.json. Recording launchers inspect plans and return bytes without executing them. No setup program, Install.cmd, install.ps1, bootstrap, real core or visible GUI was started. No real home, registry value, Desktop or network was used for the test runs.

* Compared all 18 supplied 150% reference sets with against.py and window_jobs compare after rebuilding installer_job. Reconstructed all 154 frames, 90 with bar values and 36 with a log. Shared bounds and scroll metadata matched, as did the visible toggle text bounds. Of 124,740,000 pixels, 3,608,145 differed by at least one channel unit and 1,820 by over 100, including four inside logs. Residuals include soft drawing edges as well as glyph rasterization. Pixel equality is unproved. No new reference picture is committed.
* The log keeps the source string and UTF-16 positions intact. It reserves the track and edit margins, prefers blanks and hyphens, and keeps a drive with a long path when the path wraps again. Some supplied single-continuation paths in English and Japanese visibly fit the drive prefix on the previous line. The implementation follows those frames. Check other long paths against EDIT on live Windows.
* Guarded window routing recognizes install.ps1 switches. Unknown window arguments fail without UI. Silent mode retains the generic plain-word contract. The batch start uses System32 cmd.exe with /d /s /v:off /c, quotes the absolute script and rejects percent signs in its path to avoid expansion. Rust system error details can differ from .NET inside the original error sentences. The old .config refusal text remains for compatibility even though the carrier has no CLR.
* Run tests/zip_vectors.py with a scratch directory, set CAR_INSTALLER_TEST_VECTORS to it, then run cargo test --locked -p car-installer. The ordinary suite always includes the recorded small ZIP. This run also used 36 streamed entries with independent SHA-256 values, actual source, seeded random data and repeated multi-block matches. The fixture generator with no directory rewrites only src/carrier/fixture.rs.
* The malformed suite checks every truncation of the recorded ZIP, length and CRC mismatches, impossible counts and offsets, invalid codes, distance before output, stored-block complements and overrun. The debug PE header was read directly after cargo build and has machine 0x8664 and subsystem 2. A real release PE, live DLL loading, native controls, shell and actual child execution remain integration evidence.

## Evidence index

The IDs below are the original test-ledger.json IDs. A twin checks the indicated installer behavior at the value, layout or recording-launcher boundary. It does not certify the whole old module, the final PE or a live desktop. W4b includes integration checks to schedule with the main session. Rows marked Falls away name the reason in this index. No original test was edited.

| Key | Rust test or scope |
| --- | --- |
| ASK | `run::notes_are_the_only_question_during_an_update` |
| AUD | W4b · negative layout audit fixture |
| BAR | `run::the_clock_follows_work_and_success_waits_for_the_fill` |
| BASE | `flow::routes_and_answers` |
| BLOCK | `install::stand_in::a_launch_refusal_or_blocked_file_is_final` |
| BYTES | `install::stand_in::silent_keeps_both_streams_as_bytes_and_asks_before_cmd` |
| CAP | Falls away · offscreen jobs have no capture window |
| CFG | `carrier::tests::only_the_file_beside_the_program_trips_the_config_guard` |
| CHANGE | `install::shortcut::only_the_installed_core_gets_the_change_and_both_answers_are_heard` |
| CHECK | W4b · check source contracts against the released scripts and catalogs |
| CL | W4b · exercise the cleanup deadline in a console harness |
| CLOSE | `run::fail_close_and_shutdown_at_each_step` |
| CMD | `install::tests::only_a_full_script_name_and_plain_words_reach_cmd` |
| CMDLINE | `install::stand_in::every_install_exit_and_the_original_switch_order_are_passed_through` |
| CODE | `flow::codes_and_languages` |
| COM | W4b · actual Shell link resolution and known folder |
| CONSENT | `run::maintenance_back_and_disabled_consent_cannot_start_removal_or_switch` |
| COUNT | `contracts::measured::progress_keeps_its_steps_and_speaks_the_count_and_links` |
| DB | W4b · Dashboard dispatch and integration |
| DIR | `folder::tests::taken_names_and_directory_substitution_are_refused_and_long_paths_cleaned` |
| DISK | `carrier::tests::disk_log_omits_counts_and_records_the_actual_outcome` |
| END | `contract::startup_and_end_lines_are_distinct_from_script_output` |
| ENDED | `contracts::measured::either_watcher_notice_fits_at_both_ends_of_the_scale` |
| FITS | `audit::all_sheets_fit_and_their_controls_have_names` |
| FOLLOW | `live::follows_only_until_the_other_window_is_gone_or_the_run_ends` |
| FORM | Falls away · WinForms-specific mechanism |
| FRAME | `car-platform ui::installer::fixed_taskbar_program_and_external_close` |
| GATE | `start::tests::only_the_named_download_and_the_agreed_switches and start::tests::once_only_and_a_refusal_has_no_retry` |
| HASH | `carrier::tests::digest_precedes_the_zip_and_the_checked_bytes_are_unpacked` |
| HELD | `look::kept_settings_pending_marker_and_installation_are_separate` |
| HOST | `live::a_live_packaged_ancestor_relaunches_the_window_once` |
| IMG | W4b · durable image proof, inspected here on the supplied reference frames |
| IN | W4b · exercise the built release with installer fixtures |
| KEEP | `flow::interrupted_first_and_kept_choices` |
| LG | W4b · live UI and foreground check under gui_lock |
| LINK | `folder::tests::a_junction_is_never_a_directory_to_hold + folder::tests::taken_names_and_directory_substitution_are_refused_and_long_paths_cleaned (attributes and collision only, W4b real junction)` |
| LOG | `contracts::progress_steps_and_log_survive_toggle_and_reset_next_time` |
| MAC | W4b · verify the C# source contract against scripts and archived catalogs |
| MISS | `install::stand_in::a_missing_answer_leaves_no_claim_and_uninstall_asks_nothing` |
| MOCK | W4b · real PE against inert recorder in a long temporary path |
| MODAL | `run::handover_opens_after_verify_and_the_owner_cannot_dismiss_a_modal_finish` |
| MOVE | `flow::unpack_does_not_swallow_removal_steps_and_counts_are_local` |
| NOT | `contracts::watcher_notices_and_wait_are_the_last_word` |
| NOTES | `flow::refusal_and_notes` |
| OBS | `contract::observed_records_are_bounded_and_do_not_override_a_complete_installation` |
| ONCE | `live::dashboard_is_started_only_when_neither_open_nor_starting` |
| OPT | `contracts::welcome_options_confirm_and_the_account_question` |
| ORDER | `carrier::tests::stops_in_order_before_reading_the_resource_or_opening_a_folder` |
| OTHER | Falls away here · Dashboard renderer has its own evidence |
| OWN | `remove::only_the_kept_script_and_the_direct_copy_qualify` |
| PATH | `carrier::tests::hooks_remove_the_folder_even_on_bad_paths_and_never_install` |
| PE | W4b · linked PE, manifest or published artifact |
| PIC | W4b · build-side rendering job or image proof |
| PIN | W4b · Win32 import and loader proof, CLR and P/Invoke assertions fall away |
| PS | W4b · script contract or integration with the installed core |
| READ | `look::the_desktop_check_asks_only_about_this_installation_and_cannot_write` |
| RELAY | `handover::explicit_end_missing_end_and_malformed_end` |
| RENDER | `render_job::tests::the_picture_clock_visits_the_real_pages_and_waits_for_the_bar` |
| SC | `contracts::shortcuts_are_offered_only_at_a_successful_finish_and_only_changes_run` |
| SHIM | Falls away · the WinForms shim has no place in the Rust carrier, check example exclusion in W4b |
| STEP | `flow::the_three_tables_match_the_original_prefixes_places_and_steps_in_order` |
| STILL | `carrier::tests::a_live_script_keeps_its_folder_and_a_collision_keeps_its_contents` |
| SW | `carrier::tests::switches_hooks_and_exit_codes_are_disjoint` |
| TABLE | `contracts::the_setup_and_dashboard_quote_the_shared_refusal_table` |
| THEME | `look::the_installed_look_uses_the_same_file_size_encoding_and_types` |
| WAIT | `carrier::tests::only_an_interactive_stop_can_wait_or_show_a_message` |
| WARN | `contract::every_notice_comes_from_a_line_and_the_first_blocked_file_wins` |

## W4 rows in v0630/test-ledger.json

176 rows have a Rust twin at the level indicated, 176 await W4b and 20 fall away.

| Ledger ID | Rule | Disposition |
| --- | --- | --- |
| `add_remove-1` | with the dashboard program there the command a person runs opens the installer window | W4b · DB |
| `capture_primary_screen-2` | the screen and the scale both ask it | Falls away · CAP |
| `capture_primary_screen-3` | the setup window opens on the primary screen for a picture | Falls away · CAP |
| `dashboard_start_hands_over-5` | main asks before it builds anything | W4b · DB |
| `desktop_shortcut-1` | nothing builds it from the profile | W4b · COM |
| `desktop_shortcut-2` | the two languages say one name and one variable | Twin · READ |
| `desktop_shortcut-3` | what it could not do is said in the lines the finish page reads | Twin · WARN |
| `desktop_shortcut-4` | the box starts as what is true and the switches no longer carry it | Twin · SC |
| `desktop_shortcut-5` | the finish button asks only for a change | Twin · SC |
| `desktop_shortcut-6` | a switch the command line was given is passed on once as it was | Twin · SC |
| `desktop_shortcut-7` | only a run that succeeded and is not an uninstall or a pick has the box | Twin · SC |
| `desktop_shortcut-8` | inside means inside | W4b · COM |
| `desktop_shortcut-9` | the window reads a real shortcut as the engine wrote it | W4b · COM |
| `desktop_shortcut-10` | with no seam set its folder is the one windows names | W4b · COM |
| `desktop_shortcut-11` | the change asks the installed engine and is told by its code | Twin · CHANGE |
| `desktop_shortcut-12` | the core is asked the way install ps1 asks it | Twin · CHANGE |
| `desktop_shortcut-13` | the options and maintain pages have no box | Twin · SC |
| `desktop_shortcut-14` | the finish page of a success has the soft box off where there is no shortcut | Twin · SC |
| `desktop_shortcut-15` | it starts ticked where one of ours is there on a repair and an update | Twin · SC |
| `desktop_shortcut-16` | the box reads keep where ours is already there and add where none is | Twin · SC |
| `desktop_shortcut-17` | no box after a run that failed an uninstall or a pick | Twin · SC |
| `desktop_shortcut-18` | ticked on finish it makes ours and closes | Twin · SC |
| `desktop_shortcut-19` | unticked on finish it removes ours and closes | Twin · SC |
| `desktop_shortcut-20` | the dashboards update makes one when it is ticked | Twin · SC |
| `desktop_shortcut-21` | left as it was nothing is asked and nothing changes | Twin · SC |
| `desktop_shortcut-22` | a shortcut that is not ours is said in one line and the window stays until the next finish | Twin · SC |
| `desktop_shortcut-23` | an installation that cannot be asked says so and stays open the same way | Twin · SC |
| `desktop_shortcut-24` | no dialog is ever asked for | W4b · PS |
| `desktop_shortcut-25` | the uninstall says it goes only where one of ours is there | Twin · OPT |
| `desktop_shortcut-26` | the uninstall from settings apps knows as the setup window does | W4b · LG |
| `desktop_shortcut-27` | what the installer printed of it is still said on the finish page | Twin · WARN |
| `desktop_shortcut-28` | the box reads keep by the value known when the page is built | Twin · SC |
| `desktop_shortcut-29` | the options and maintain pages do not build it and the finish page does | Twin · SC |
| `desktop_shortcut-30` | only the finish button changes the desktop | Twin · SC |
| `edition_change_accounts-1` | the switch is passed only when ticked on the change it belongs to | Twin · BASE |
| `edition_change_accounts-2` | it is never passed where it means nothing | Twin · BASE |
| `edition_change_accounts-3` | a switch the setup program was given is the boxs first answer and kept to its case | Twin · BASE |
| `edition_change_accounts-4` | the window reads the folder as the purge does | Twin · HELD |
| `edition_change_accounts-5` | leaving the advanced edition says what becomes of them and offers the box off | Twin · OPT |
| `edition_change_accounts-6` | nothing else has the sentence or the box | Twin · OPT |
| `edition_change_accounts-7` | the other change keeps its own box | Twin · OPT |
| `edition_change_accounts-8` | the page is the one that asks before replacing the other edition | Twin · CONSENT |
| `edition_change_accounts-9` | the setup program presets the box from its command line | Twin · OPT |
| `finished_page_stands-1` | an installation runs only while another holds the installers lock | W4b · DB |
| `finished_page_stands-2` | with no installer running a request leaves the picks finished page standing | W4b · DB |
| `finished_page_stands-3` | a later update still closes the finished page and is answered after decision 15 | W4b · DB |
| `finished_page_stands-4` | while its own install runs a request is still not its to answer | W4b · DB |
| `finished_page_stands-5` | a request closes the finished page only while an installation runs | W4b · DB |
| `finished_page_stands-6` | both installs follow the window until it was closed and open nothing after an answer | W4b · DB |
| `finished_page_stands-7` | the finished page is the persons to close | Twin · MODAL |
| `gui_chrome_sources-6` | the dashboard and the setup window install their caption in their first card | W4b · LG |
| `gui_chrome_sources-7` | nothing a person acts on drags the window | W4b · LG |
| `gui_finished_page-1` | a finished pick or update waits for the person to close it | W4b · LG |
| `gui_first_frame-1` | the font thread starts before anything else | Falls away · FORM |
| `gui_first_frame-2` | the profile is started only for a window that opens | Falls away · FORM |
| `gui_one_setup_window-1` | one visible window during setup | W4b · LG |
| `gui_pick_close-1` | every close but the sessions end is refused while it runs | Twin · CLOSE |
| `gui_pick_close-2` | a pick whose run never ended in the window is not a failure | W4b · DB |
| `gui_pick_close-3` | a failure is never shown with nothing under it | W4b · DB |
| `gui_pick_close-4` | a close while it runs neither ends the window nor the run | Twin · CLOSE |
| `gui_pick_close-5` | each close was refused the one way and the finish closes it | Twin · MODAL |
| `gui_pick_hidden-1` | the pick follows its run until it has ended | Twin · FOLLOW |
| `gui_pick_hidden-2` | the window is not hidden with its owner while it runs | Twin · FRAME |
| `gui_pick_hidden-3` | the owner minimized neither ends the window nor hides the run | W4b · LG |
| `gui_pick_hidden-4` | shown again after its loop ended it still hears how the run ended | W4b · LG |
| `gui_pick_window-1` | the pick runs in the installer window as an install of another version | W4b · DB |
| `gui_pick_window-2` | the window hears each line with the progress lines asked for | W4b · DB |
| `gui_pick_window-3` | pick line still gets the whole printed text | W4b · DB |
| `gui_pick_window-4` | the force rule and the command line are as they were | W4b · DB |
| `gui_pick_window-5` | after the window the words are the ones the pick always said | W4b · DB |
| `gui_pick_window-6` | an installed pick closes this dashboard as an update does | W4b · DB |
| `gui_pick_window-7` | the window names it an install of another version | W4b · DB |
| `gui_pick_window-8` | the bar reads the picks own ask line | Twin · STEP |
| `gui_pick_window-9` | the window gets the picks code | W4b · DB |
| `gui_pick_window-10` | a pick has no notes page and an update keeps its own | Twin · BASE |
| `gui_pick_window-11` | it is headed as an install of another version never an update | W4b · DB |
| `gui_reopen_behind_finish-2` | main decides it from the command line before the window is made | W4b · DB |
| `gui_setup_start-1` | the Dashboard starts only the setup program from the chosen download | Twin · GATE |
| `gui_v0620_audit-9` | the installer bar tells a screen reader it moved | Twin · COUNT |
| `gui_v0623_motion-39` | nothing in the installer is windows own link | Twin · COUNT |
| `gui_v0624_setup_600-1` | 600 × 600 at the usual text size | Twin · COUNT |
| `gui_v0624_setup_corner-1` | it is a fixed window with no maximise box | Twin · FRAME |
| `gui_v0624_setup_corner-2` | where it is wanted the setup window has the dashboard s corner | W4b · LG |
| `gui_v0624_setup_corner-3` | its size is its client area as before | Twin · FITS |
| `gui_v0624_setup_corner-4` | no edge resizes it anywhere | Twin · FRAME |
| `gui_v0624_setup_corner-5` | it drags by its header and ground and its buttons are its own | W4b · LG |
| `gui_v0624_setup_corner-6` | minimised it has windows corner and back it is exactly as it was | W4b · LG |
| `gui_v0624_setup_corner-7` | another language keeps the corner | W4b · LG |
| `gui_v0624_setup_corner-8` | where it is not wanted nothing is made and the window is as it was | W4b · LG |
| `gui_v0624_setup_corner-9` | the setup window asks for its corner with the dashboard s one call | W4b · LG |
| `gui_v0624_setup_corner-10` | every way the setup window is shown is that one window | W4b · LG |
| `gui_v0624_setup_corner-12` | the setup window s drawing cuts the same corner | W4b · PIC |
| `host_app-1` | a packaged ancestor is inside and its family is kept | Twin · HOST |
| `host_app-2` | no package anywhere is outside | Twin · HOST |
| `host_app-3` | a parent created after its child ends the walk outside | Twin · HOST |
| `host_app-4` | a parent that cannot be opened ends the walk outside | Twin · HOST |
| `host_app-5` | a cycle stops at once | Twin · HOST |
| `host_app-6` | the walk goes no further than its steps | Twin · HOST |
| `host_app-7` | the relaunch passes the arguments on once and marks them | Twin · HOST |
| `host_app-8` | every word of it allows for an ancestor that keeps no private view | W4b · PS |
| `host_app-9` | inside the check over runs outside and ends with its code | W4b · PS |
| `host_app-10` | a relaunch that fails runs it here and says so once | W4b · PS |
| `host_app-11` | a watcher that started after the setup s wait ends the check over with 0 | W4b · PS |
| `host_app-12` | only a 2 is looked at again | W4b · PS |
| `host_app-13` | the mark and a run outside any app run it here | W4b · PS |
| `host_app-14` | the downgrade s remove entry runs outside as the repair does | W4b · PS |
| `host_app-15` | a failed conversion s watcher start runs outside as the repair does | W4b · PS |
| `host_app-16` | the two scripts carry one gate | W4b · PS |
| `host_app-17` | both the Dashboard and the setup programs ask whether they run inside another app | W4b · DB |
| `host_app-18` | the dashboard asks before the bridge and relaunches itself marked | W4b · DB |
| `host_app-19` | the setup window asks before it opens and relaunches itself marked | Twin · HOST |
| `host_app-22` | the three maintenance actions refuse while stuck inside | W4b · DB |
| `host_app-23` | the setup window says so before it installs or removes | Twin · OPT |
| `host_app-24` | the dashboard after finish is started in front | W4b · LG |
| `host_app-25` | a window a person opened brings itself forward | W4b · LG |
| `install_motion-1` | what a picture is made from reads no korean document | W4b · PIC |
| `install_motion-2` | the scenes walk the pages in the windows order | Twin · RENDER |
| `install_motion-3` | each step of the run is named long enough to read | W4b · PIC |
| `install_motion-4` | the run begins with the setup programs own line naming its archive | W4b · PIC |
| `install_motion-5` | every line moves the window on | Twin · RENDER |
| `install_motion-6` | the picture shim is in no program a person gets | Falls away · SHIM |
| `install_motion-7` | the picture shim is in no program a person gets | Falls away · SHIM |
| `install_motion-8` | the picture shim is in no program a person gets | Falls away · SHIM |
| `install_motion-9` | the picture shim is in no program a person gets | Falls away · SHIM |
| `install_motion-10` | the shim drives the window only through doors it has | Twin · RENDER |
| `install_motion-11` | a made picture is the bytes its manifest records from the inputs it records | W4b · PIC |
| `install_motion-12` | what a picture is made from moves with its plan the setup window and its code | W4b · PIC |
| `install_motion_clock-1` | the real progress bar follows the picture clock | Twin · RENDER |
| `install_motion_window-1` | drive the real pages from a picture job | Twin · RENDER |
| `installer_blocked_program-1` | report a missing or blocked program | Twin · BLOCK |
| `installer_chosen_python_line-1` | the setup windows step still reads the bundled line first | Twin · STEP |
| `installer_codex_wait-1` | a codex that does not answer in time is ended and the answer is timed out | W4b · PS |
| `installer_codex_wait-2` | a codex that answers in time is read as before | W4b · PS |
| `installer_codex_wait-3` | under the bootstraps strict mode an answer in time is read | W4b · PS |
| `installer_codex_wait-4` | an answer without the timed out key is read under strict mode | W4b · PS |
| `installer_codex_wait-5` | the limit is five minutes and the window says the same | W4b · PS |
| `installer_codex_wait-6` | a step line is said before codex is asked | W4b · PS |
| `installer_codex_wait-7` | a timed out list is said with what to do and codex is not asked again | W4b · PS |
| `installer_codex_wait-8` | after unpacking each uninstall step begins in turn | Twin · MOVE |
| `installer_codex_wait-9` | the bar never goes back and stands still inside the unpacking share | Twin · MOVE |
| `installer_codex_wait-10` | while codex is asked the list shows that wait under way and the step before it done | Twin · NOT |
| `installer_codex_wait-11` | the finish page says the plugin was left and what to do | Twin · NOT |
| `installer_kept_choices-1` | kept advanced choices are said to come back | Twin · KEEP |
| `installer_kept_choices-2` | without both records each feature starts off as before | Twin · KEEP |
| `installer_kept_choices-3` | the standard edition says neither | Twin · KEEP |
| `installer_kept_choices-4` | over an installation nothing comes back this way | Twin · KEEP |
| `installer_kept_choices-5` | the window reads the same file and word | Twin · HELD |
| `installer_left_stopped-1` | an update that leaves the watcher stopped | Twin · NOT |
| `installer_page_fill-1` | the welcome page has three numbered points between the guide and the language | Twin · OPT |
| `installer_page_fill-2` | the dashboards and the uninstalls pages have no welcome points | Twin · BASE |
| `installer_page_fill-3` | a first installation says what is installed and that no administrator rights are needed | Twin · OPT |
| `installer_page_fill-4` | an update and a change of edition say what they keep instead | Twin · BASE |
| `installer_page_fill-5` | the list is the steps this run takes in the installers order | Twin · STEP |
| `installer_page_fill-6` | each line marks the steps done under way and still to come as the step advances | Twin · MOVE |
| `installer_page_fill-7` | a progress line or a line of no step moves nothing in the list | Twin · MOVE |
| `installer_page_fill-8` | a step the run passes without taking it leaves the list | Twin · MOVE |
| `installer_page_fill-9` | the progress page shows the steps and the log at once by default | Twin · LOG |
| `installer_page_fill-10` | the toggle hides and shows only the log and the steps never move | Twin · COUNT |
| `installer_page_fill-11` | the keyboard goes steps then the log then the buttons | Twin · LOG |
| `installer_page_fill-12` | the log follows its newest line | W4b · IMG |
| `installer_page_fill-13` | what a person hid is not remembered between runs | Twin · LOG |
| `installer_page_fill-14` | the finished page keeps the log as the run left it | Twin · LOG |
| `installer_page_fill-15` | the list is made only by the installers own lines | Twin · STEP |
| `installer_page_fill-16` | every listed step has its words in every catalog | Twin · CODE |
| `installer_page_fill-17` | nothing is cut overlaps or leaves the card | Twin · FITS |
| `installer_page_fill-18` | the progress page with its log cuts nothing overlaps nothing and leaves no card | Twin · FITS |
| `installer_page_fill-19` | at windows usual text size the window stays 600 by 600 in every way in english and korean at every scaling | Twin · COUNT |
| `installer_page_fill-20` | where it does not fit the window is as tall as its tallest page needs and never shorter than 600 | Twin · FITS |
| `installer_page_fill-21` | the step list gives the room evenly as little as needed and never below its floor | Twin · FITS |
| `installer_page_swap-1` | a page change completes in one frame at a stable size | W4b · IMG |
| `installer_prepare_step-1` | the early files milestone has its own step | Twin · STEP |
| `installer_progress_lines-1` | the variable is one name everywhere | W4b · PS |
| `installer_progress_lines-2` | a progress line is read and nothing else is | Twin · MOVE |
| `installer_progress_lines-3` | a share fills the gap to the next milestone and never passes it | Twin · MOVE |
| `installer_progress_lines-4` | the next milestone is the nearest place beyond | Twin · MOVE |
| `installer_progress_lines-5` | progress moves forward only and only for the step under way | Twin · MOVE |
| `installer_progress_lines-6` | without progress lines the bar reads the lines as it did | Twin · MOVE |
| `installer_progress_lines-7` | the window follows the counts and a milestone still begins its step | Twin · MOVE |
| `installer_progress_lines-8` | the window keeps progress lines out of the log | Twin · LOG |
| `installer_progress_lines-9` | only the finish fills the bar | Twin · BAR |
| `installer_progress_lines-10` | the glide closes on the target never past it never back | Twin · BAR |
| `installer_progress_lines-11` | nothing moves under a capture or out of sight and reduced motion jumps | W4b · PIC |
| `installer_progress_lines-12` | a setup program asks only for its window | Twin · MISS |
| `installer_progress_lines-14` | the uninstall from settings asks for its window | Twin · OWN |
| `installer_rust_files_line-1` | advance on either the Rust or earlier Python copy line | Twin · STEP |
| `installer_signin_kept-1` | the window and the installer name the same file | Twin · HELD |
| `installer_signin_kept-2` | a kept off choice starts the switch off and passes skip startup | Twin · KEEP |
| `installer_signin_kept-3` | with no record or a kept on choice the switch starts on | Twin · KEEP |
| `installer_signin_kept-4` | the command lines skip startup still wins | Twin · KEEP |
| `installer_started_again-1` | the line is the start of install ps1s started again line and of no other | W4b · CHECK |
| `installer_started_again-2` | neither line starts with the other | W4b · CHECK |
| `installer_started_again-3` | the line is the one install ps1 prints before update or repair | W4b · PS |
| `installer_started_again-4` | the finish page shows the box for the line and never beside the left stopped one | Twin · NOT |
| `installer_started_again-5` | the light is the running watchers not the stopped ones | Twin · NOT |
| `installer_started_again-6` | the audit lays the started again finish out beside the left stopped one | Twin · ENDED |
| `installer_started_again-7` | a watcher started again is told on the finish page | Twin · NOT |
| `installer_started_again-8` | a watcher left stopped keeps its own box and not this one | Twin · NOT |
| `installer_started_again-9` | a plain update shows neither | Twin · NOT |
| `installer_started_again-10` | the two boxes never both show | Twin · NOT |
| `installer_started_again-11` | every catalog says it in its own words | Twin · NOT |
| `installer_started_again-12` | nothing is cut off at the smallest and the largest scaling | Twin · ENDED |
| `installer_window-1` | each way it is shown has its pages | Twin · BASE |
| `installer_window-2` | each answer is one of install ps1s own switches and silent is always passed | Twin · BASE |
| `installer_window-3` | an edition change starts only once it is asked for | Twin · CONSENT |
| `installer_window-4` | a finished run says its code and offers the dashboard only after a success | Twin · CLOSE |
| `installer_window-5` | the window shows the phase light it is in | Twin · CLOSE |
| `installer_window-6` | the bar follows the scripts lines forward only | Twin · MOVE |
| `installer_window-7` | the languages are l10ns | Twin · CODE |
| `installer_window-8` | the edition is install ps1s rule | Twin · HELD |
| `installer_window-9` | the home and the version are install ps1s | Twin · OBS |
| `installer_window-10` | an update shows what is new and opens the dashboard by itself | Twin · ASK |
| `installer_window-11` | what is new is the versions own section of the changelog | Twin · NOTES |
| `installer_window-12` | the notes page shows plain text not markdown | Twin · NOTES |
| `installer_window-13` | the setup window opens in the installations own look | Twin · THEME |
| `installer_window-14` | the finish page and the log say the exit code | Twin · LOG |
| `installer_window-15` | the log wraps and has only the wells own scroll bar | W4b · IMG |
| `installer_window-16` | the notes pages wait is not the installers time | Twin · ASK |
| `installer_window-17` | a setup program given uninstall shows the uninstall | Twin · BASE |
| `installer_window-18` | over its own version it offers repair and remove | Twin · CONSENT |
| `installer_window-19` | each code says what it means | Twin · CODE |
| `installer_window-20` | every line the bar reads is one the scripts print | W4b · MAC |
| `installer_window-21` | each table moves forward | Twin · STEP |
| `installer_window-22` | every word it says is in every catalog with its english beside it | W4b · CHECK |
| `installer_window-23` | nothing is cut off in any language at any scaling or text size | Twin · FITS |
| `installer_window-24` | the audit finds what does not fit | W4b · AUD |
| `installer_window-25` | the uninstall window opens normal and in front | W4b · LG |
| `installer_window-26` | the Dashboard and the setup program run the one installer window | W4b · DB |
| `installer_window-27` | no console window appears in the windows mode | W4b · PE |
| `installer_window-28` | the window is never closed while the installer runs | Twin · CLOSE |
| `installer_window-29` | it asks for no elevation and writes nothing under hklm | W4b · PE |
| `installer_window-30` | the uninstall runs only this installations kept script and tidies only its own folder | Twin · OWN |
| `installer_window_answers-1` | the window paints and answers throughout | W4b · LG |
| `motion_face_pinned-2` | each language then takes its own windows face | W4b · PIC |
| `motion_face_pinned-3` | the setup window drawn for a picture starts from segoe ui | W4b · PIC |
| `motion_press_keeps_hover-1` | a hover left on the progress page is nothing to note | W4b · PIC |
| `motion_render_clock-1` | a clocked render answers windows animation switch itself | Twin · RENDER |
| `motion_render_clock-2` | every frame was drawn and every read answered | W4b · PIC |
| `motion_render_clock-3` | the current tab glides | Falls away · OTHER |
| `motion_render_clock-4` | a hover glides from the frame it came in | Falls away · OTHER |
| `motion_render_clock-5` | the busy look holds for busy hold then glides | Falls away · OTHER |
| `motion_render_clock-6` | a call that ends inside the hold shows nothing | Falls away · OTHER |
| `motion_render_clock-7` | a paused window opened again glides out of the call in flight | Falls away · OTHER |
| `motion_render_clock-8` | a dialog built for each frame is drawn at rest | Falls away · OTHER |
| `motion_render_clock-9` | the dialog s close glides from the frame the pointer came onto it | Falls away · OTHER |
| `motion_render_clock-10` | the drop down s open look glides in and out | Falls away · OTHER |
| `motion_window-2` | a job is taken only beside a capture s event | Falls away · CAP |
| `no_console_windows-1` | the scan finds the windows starts | W4b · PE |
| `no_console_windows-2` | the window starts no interpreter and no c sharp launcher is left | W4b · PE |
| `no_console_windows-3` | every console program the window starts gets a hidden console | W4b · PE |
| `no_console_windows-4` | the window reaches no other process api | W4b · PE |
| `no_console_windows-5` | the window is a gui program and the mcp launcher a console one | W4b · PE |
| `no_console_windows-6` | it is a windows program the person starts | W4b · PE |
| `no_console_windows-7` | its one start has no window | Twin · CMD |
| `no_console_windows-8` | its build gets no window | W4b · PE |
| `pick_saved_accounts-1` | the first version is the one whose installer has the switch and the window agrees | W4b · DB |
| `pick_saved_accounts-2` | a pick from the advanced edition to the standard one offers the deletion as the setup window does | W4b · DB |
| `pick_saved_accounts-3` | nothing else offers it | W4b · DB |
| `pick_saved_accounts-4` | an accounts folder with no saved account in it has nothing to say or delete | Twin · HELD |
| `pick_saved_accounts-5` | the confirmation says what becomes of the accounts and offers the box in the setup windows words | W4b · DB |
| `pick_saved_accounts-6` | the pick passes the switch the setup window passes once and only for the change | W4b · DB |
| `pick_saved_accounts-7` | the flow offers it to a pick as to the setup windows change | W4b · DB |
| `pinned_stills-2` | the render mode alone pins and only when the job names a scale | W4b · PIC |
| `pinned_stills-3` | the controls steps in points follow the font factor | W4b · PIC |
| `pinned_stills-4` | the setup windows still is framed by the windows own code | W4b · PIC |
| `pinned_stills-6` | the render mode frames no title bar | W4b · PIC |
| `pinned_stills-7` | the kept title bars are gone and nothing reads them | W4b · PIC |
| `pinned_stills-8` | draw window draws offscreen and captures only when asked | W4b · PIC |
| `pinned_stills-9` | a still drawn offscreen is the render jobs framed still | W4b · PIC |
| `pinned_stills-10` | staleness asks the drawn dpi and reads an older manifest | W4b · PIC |
| `pinned_stills-11` | the manifest says how the window was drawn | W4b · PIC |
| `pinned_stills-12` | every window job is drawn at the pinned scale | W4b · PIC |
| `pinned_stills-13` | the overview drawn offscreen and breathed is the committed picture | Falls away · OTHER |
| `render_machine_pins-3` | the setup render is never in high contrast | W4b · PIC |
| `render_machine_pins-4` | the pinned scale s font is at windows default size and style | W4b · PIC |
| `render_machine_pins-5` | the pins are in both programs the pictures are drawn by | W4b · PIC |
| `setup_answers-1` | install ps1 says the tables text | W4b · PS |
| `setup_answers-2` | the window says the tables text and reads it back | Twin · TABLE |
| `setup_answers-3` | a missing watcher host is refused before the core claims the home | W4b · IN |
| `setup_answers-4` | the standard edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-5` | the advanced edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-6` | a migration whose setup fails puts the python version back | W4b · IN |
| `setup_answers-7` | another edition is refused with 14 and nothing changes | W4b · IN |
| `setup_answers-8` | the setup program installs what it is handed and refuses another edition | W4b · IN |
| `setup_answers-9` | an uninstall keeps the data and a purge takes it | W4b · IN |
| `setup_answers-10` | an answer for this home and this core is not asked again | W4b · PS |
| `setup_answers-11` | the answer is gone before anything is started | W4b · PS |
| `setup_answers-12` | a pair without this runs token is asked again | W4b · PS |
| `setup_answers-13` | an answer whose marker is gone is asked again | W4b · PS |
| `setup_answers-14` | an answer never claims a folder that is not ours | W4b · PS |
| `setup_answers-15` | a marker that is no plain file is asked again | W4b · PS |
| `setup_answers-16` | an answer for another home is asked again | W4b · PS |
| `setup_answers-17` | an answer of another core or half an answer is asked again | W4b · PS |
| `setup_answers-18` | the setup programs whole run starts the core once before the copy | W4b · IN |
| `setup_answers-19` | a missing watcher host is refused before the core claims the home | W4b · IN |
| `setup_answers-20` | the standard edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-21` | the advanced edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-22` | a migration whose setup fails puts the python version back | W4b · IN |
| `setup_answers-23` | another edition is refused with 14 and nothing changes | W4b · IN |
| `setup_answers-24` | the setup program installs what it is handed and refuses another edition | W4b · IN |
| `setup_answers-25` | an uninstall keeps the data and a purge takes it | W4b · IN |
| `setup_answers-26` | an archive without one is refused before anything is claimed | W4b · IN |
| `setup_answers-27` | over an installed version it says that one goes on | W4b · IN |
| `setup_answers-28` | one taken after the copy undoes the copy | W4b · IN |
| `setup_answers-29` | one taken before or during setup is the reason setup failed | W4b · IN |
| `setup_answers-30` | one taken by the health check is the last word | W4b · IN |
| `setup_answers-31` | a missing watcher host is refused before the core claims the home | W4b · IN |
| `setup_answers-32` | the standard edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-33` | the advanced edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-34` | a migration whose setup fails puts the python version back | W4b · IN |
| `setup_answers-35` | another edition is refused with 14 and nothing changes | W4b · IN |
| `setup_answers-36` | the setup program installs what it is handed and refuses another edition | W4b · IN |
| `setup_answers-37` | an uninstall keeps the data and a purge takes it | W4b · IN |
| `setup_answers-38` | with an answer the installed core is asked before the engine is started | W4b · PS |
| `setup_answers-39` | with an answer an engine nobody knows is never started | W4b · PS |
| `setup_answers-40` | an inherited pair still has plugin support known before a file moves | W4b · PS |
| `setup_answers-41` | without an answer the archives core is asked first as before | W4b · PS |
| `setup_answers-42` | a missing watcher host is refused before the core claims the home | W4b · IN |
| `setup_answers-43` | both watchers name their objects by their own rules and the names agree | W4b · PS |
| `setup_answers-44` | the standard edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-45` | the advanced edition updates from v0626 repairs and goes back | W4b · IN |
| `setup_answers-46` | a migration whose setup fails puts the python version back | W4b · IN |
| `setup_answers-47` | another edition is refused with 14 and nothing changes | W4b · IN |
| `setup_answers-48` | the setup program installs what it is handed and refuses another edition | W4b · IN |
| `setup_answers-49` | an uninstall keeps the data and a purge takes it | W4b · IN |
| `setup_answers-50` | it asks first and hands the answer to install cmd | Twin · BYTES |
| `setup_answers-51` | without an answer install cmd runs as before and nothing stale is passed on | Twin · MISS |
| `setup_answers-52` | an uninstall asks nothing | Twin · MISS |
| `setup_answers-53` | a new core that did not start stops it before install cmd | Twin · BLOCK |
| `setup_answers-54` | a setup program that does not start stops it in the same words | Twin · BLOCK |
| `setup_capture-1` | a capture is never brought to the front | Falls away · CAP |
| `setup_capture-2` | the setup window opens without taking the foreground under a capture | Falls away · CAP |
| `setup_finish_opens_once-1` | with none open it starts the dashboard | Twin · ONCE |
| `setup_finish_opens_once-2` | an open window comes forward and none is started | Twin · ONCE |
| `setup_finish_opens_once-3` | one still starting starts none | Twin · ONCE |
| `setup_finish_opens_once-4` | a missing program is not started | Twin · ONCE |
| `setup_finish_opens_once-5` | finish opens the dashboard through the shared look | W4b · DB |
| `setup_finish_opens_once-6` | Finish uses the Dashboard's own look for an open window | W4b · DB |
| `setup_finish_opens_once-7` | the mark and the answer are the window s own | W4b · DB |
| `setup_handover-1` | a verified release names and runs its own setup program | W4b · IN |
| `setup_mirrored-1` | mirror the setup window for a right-to-left language | W4b · IMG |
| `setup_monitor_scale-1` | use the opening monitor’s scale | W4b · LG |
| `setup_progress_window-1` | the switch takes the three handovers and nothing else | Twin · END |
| `setup_progress_window-2` | the flow is the updates progress closing by itself | Twin · END |
| `setup_progress_window-3` | every line reaches the window until the end line whose code it answers | Twin · RELAY |
| `setup_progress_window-4` | an input that ends without the end line is a run that did not finish | Twin · RELAY |
| `setup_progress_window-5` | the log ends with the contracts handover line | Twin · RELAY |
| `setup_progress_window-6` | the handovers window has the dashboards size and closes once it ended well | Twin · MODAL |
| `setup_progress_window-7` | the handovers window opens where the work stands | Twin · MODAL |
| `setup_progress_window-8` | the place it opens at is the bootstraps last | W4b · PS |
| `setup_progress_window-9` | a handover that did not finish stays on its finish page | Twin · MODAL |
| `setup_progress_window-10` | the setup program and the window say the same switch and end line | W4b · PS |
| `setup_progress_window-11` | the window program answers the switch with the progress window | W4b · DB |
| `setup_window_log-1` | the window s run is kept in the setup log with its code last | Twin · DISK |
| `setup_window_log-2` | the counts move the bar but stay out of the log | Twin · DISK |
| `setup_window_log-3` | each run makes the file new | Twin · DISK |
| `setup_window_log-4` | only the log is left in the temporary folder | Twin · DISK |
| `setup_window_log-5` | the window runs through the log and the name is the handovers | W4b · IN |
| `setup_words-1` | the installer and the bootstrap ask for english and nothing else does | W4b · PS |
| `setup_words-2` | the setup window s finished page and the log agree | Twin · LOG |
| `uninstall_still_running-1` | the uninstall has its own sentence before the installer s | Twin · NOT |
| `update_ended_by_itself-1` | a watcher started again is the last word | Twin · NOT |
| `update_reopens_on_page-2` | the new dashboard this window opens is started on the page | W4b · DB |
| `update_reopens_on_page-4` | the window and the setup program name the same variable | Twin · GATE |
| `welcome_disc_centred-1` | center each disc on its full welcome point | W4b · IMG |
| `window_core-5` | the desktop shortcut asks the core | Twin · CHANGE |
| `window_open_findings-1` | the limit is generous | Twin · LOG |
| `window_open_findings-2` | the uninstall says still running and leaves the script alone | Twin · NOT |
| `window_open_findings-3` | the setup window says still running and a console waits as it did | W4b · LG |
| `window_open_findings-4` | the folder a script still runs from is not removed | Twin · STILL |
| `window_open_findings-7` | the light is named by every write of the headline | W4b · LG |
| `window_open_findings-8` | nothing holds a process object of its own undisposed | W4b · LG |
| `advanced_autoswitch_security-1` | the uninstall question says so where copies are kept | Twin · OPT |

## Additional tests/test_setup.py rows

16 rows have a Rust twin at the level indicated, 14 await W4b and 0 fall away.

| Ledger ID | Rule | Disposition |
| --- | --- | --- |
| `setup-1` | it carries the archive byte for byte and its digest | W4b · PE |
| `setup-2` | building it leaves the archive as it was | W4b · PE |
| `setup-3` | two builds of one archive are one file and another archive another | W4b · PE |
| `setup-4` | a program that is not one is refused by the reader | W4b · PE |
| `setup-5` | it is a windows program for x64 that asks for no elevation | W4b · PE |
| `setup-6` | its name and version resource say the edition | W4b · PE |
| `setup-7` | it runs the archives own install cmd in its folder with the arguments | Twin · CMDLINE |
| `setup-8` | install cmds exit code is its own | Twin · CMDLINE |
| `setup-9` | the silent switch is passed on like any other | Twin · CMDLINE |
| `setup-10` | an argument cmd would read as more than a word is refused | Twin · SW |
| `setup-11` | damaged bytes stop it before anything is unpacked | Twin · HASH |
| `setup-12` | an entry that would land outside its folder is refused | Twin · PATH |
| `setup-13` | a folder that is already there is refused a junction too | Twin · LINK |
| `setup-14` | a fresh folder is unpacked into and removed and a hooks name is a plain one | Twin · PATH |
| `setup-15` | no dll is loaded from its own folder nor from the current one | W4b · PE |
| `setup-16` | a config file beside it stops it | Twin · CFG |
| `setup-17` | a long temporary folder is unpacked into run and removed | W4b · MOCK |
| `setup-18` | with the switch it ends by itself with its own code | Twin · WAIT |
| `setup-19` | the guides way to run it from powershell waits and gives the exit code | W4b · PE |
| `setup-20` | the first thing main does is take dlls from system32 alone or stop | Twin · ORDER |
| `setup-21` | it calls into kernel32 alone by exact names | W4b · PIN |
| `setup-22` | it reaches no network no registry and starts only cmd from system32 | W4b · PE |
| `setup-23` | without the switch or a hook it is the window and a stop is a message box | Twin · WAIT |
| `setup-24` | every stop asks whether it may wait and silent says no | Twin · WAIT |
| `setup-25` | its own exit codes are apart from install cmds and from each other | Twin · SW |
| `setup-26` | every file it writes or removes goes by its long name | Twin · DIR |
| `setup-27` | a closed console window is heard and the folder removed first | W4b · CL |
| `setup-28` | no console handler is added or taken away after the one that waits for the folder | W4b · CL |
| `setup-29` | it unpacks the bytes it checked | Twin · HASH |
| `setup-30` | other setup checks including release, manifest, workflow and documentation | W4b · PE |
