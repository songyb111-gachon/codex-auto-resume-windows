# W4b · Windows release build

## Published files

Both ZIPs keep the install scripts, plugin tree, data, handover marker, compatibility entries and console/GUI boundaries of the preceding release. Rust now produces all three Windows programs in each distribution.

| Destination | Cargo producer | Contract |
|---|---|---|
| `payload/CodexAutoResumeSettings.exe` | standard `car-window` / advanced `car-adv-window` | Cargo names the latter `CodexAutoResumeSettingsAdvanced`. Its installed and resource names have no suffix. |
| `payload/app/bin/CodexAutoResume.exe` | standard `car-tray` | Identical in both archives. The edition-specific `car_core.dll` stays beside it. |
| `payload/app/mcp/codex-auto-resume-mcp.exe` | standard `car-bin` | One console launcher for both. |
| `payload/app/bin/codex-auto-resume-setup.exe` | each workspace's core build | The bootstrap handover target, separate from the download. |
| `CodexAutoResume[-Advanced]-Setup-v<VERSION>.exe` beside each ZIP | standard `car-installer`, binary `car-setup-carrier` | Archive basename, byte count and lowercase SHA-256 compiled into the carrier. Language-neutral RT_RCDATA 101 contains exactly the published ZIP. Each ZIP and installer has its own SHA-256 sidecar. |

`car-bin/window_resource.rs` shares the version writer, splits the product ICO into group 1 and RT_ICONs, links the role's own manifest and sets the dependent load flag. All four targets use native x64 GUI, asInvoker and long paths. Dashboard and setup declare per-monitor v2. The host retains SegmentHeap without declaring DPI awareness. The release workflow checks two independent builds. The edition rebuild omits the entire advanced tree. Pictures still use the old sources.

## Caller review

These are source checks in this worktree. No interactive acceptance is implied.

| Starter | Command tail | Answer |
|---|---|---|
| `car-bin/setup.rs` start and repair, `cli.rs` sign-in, `car-control/lifecycle.rs` and `codexstart.rs` | `--home HOME run` via `car-platform/startup.rs` | `car-tray/start.rs` accepts, loads the adjacent DLL and negotiates ABI 1. Empty and `run` also accepted. |
| `car-watcher/launcher.rs` child | `run --supervised-child` | Accepted. Relaunch on newer state uses the accepted run argument. Unknown watcher arguments return 2 before DLL load. |
| `car-bin/cli.rs` shortcut, `car-installer/live.rs` Finish | no arguments | Dashboard opens or offers an existing peer the request. Finish checks for an existing or starting window first. |
| `car-bin/lib.rs` handover finish | empty or `--page=PAGE` | Reuses an open window first. Standard recognizes six pages, advanced also parses advanced and chat. |
| `car-bin/seam.rs`, tray and notification actions via `car-watcher/dashboard.rs` | empty, `--page=PAGE`, Pending with `--dialog=KIND:KEY:THREAD`, or `--page=advanced --capability=codex_chat --chat=THREAD` | Shared parser accepts message and once_words rows. The advanced plug parses both. It consumes capability on the advanced page and the thread on the chat page. Verify the actual transition. |
| `src/setup/rust/install.ps1`, Open-ClosedDashboard | empty, `--page=PAGE`, or the saved line plus `--after-update` | Parser accepts settings, maximized, outside, page, section, theme, design, bounds, frame, reopened and focus. Standard ignores advanced and chat values. Shared peer validation lists six standard pages. With --after-update, hand_over drops advanced and chat page names. The advanced plug accepts --focus=page.advanced but drops --focus=page.chat. Verify page and focus restoration with an existing peer. |
| `car-bin/handed.rs`, nonsilent bootstrap | `--setup-progress update`, `another` or `install` | **Gap**. Recognized in `car-window/start.rs`, returns 1 in `app.rs` before dispatch to car-installer. |
| `car-platform/addremove.rs`, then `car-installer/remove.rs` | `--uninstall SCRIPT`, then `--uninstall-from HOME PID` | **Gap**. Same early return 1 in both editions. |

The main class remains `WindowsForms10.CodexAutoResume.Window` (`car-platform/src/ui/window/raw.rs`). Keep the path, visibility, owner and CARP/OPEN checks for released peers. Live handover across releases is outstanding.

## Measured here

Bytes on disk for the same staged payload, with the two GUI programs and the setup builder changed. The baseline used the checkout's C# compilers and the old setup script. These are local comparisons, not sizes taken from a published download.

| File | Standard before | Standard now | Advanced before | Advanced now |
|---|---:|---:|---:|---:|
| Dashboard | 1,107,968 | 6,708,224 | 1,519,104 | 7,287,296 |
| Host | 541,696 | 4,740,096 | 541,696 | 4,740,096 |
| ZIP | 13,150,477 | 16,696,311 | 21,828,143 | 25,463,316 |
| Setup | 13,747,712 | 21,084,672 | 22,425,600 | 29,851,648 |

The published locale paths now take their bytes from car-words, the same catalogs the binaries compile. The staging tests compare every language. The baseline uses these same catalogs. The Python edition's old builders and the motion and picture producers still have their C# inputs.

* Built both release workspaces offline with two Cargo jobs. After the standard lockfile changed, packaging refused the older outputs. Rebuilt the standard window, host and MCP launcher by target. Selecting targets can change feature resolution and bytes. The final CI comparison therefore builds whole workspaces twice in independent output trees and compares every top-level EXE and DLL, requiring all four GUI/launcher paths.
* Repacked both ZIPs from those Cargo outputs in a separate folder and compared bytes and sidecars. Both matched. Rebuilt both setup programs with `make_setup.py --check` from the adjacent ZIP in a new folder. Both matched. This proves local repacking and relinking. Clean double compilation and the (e) export without src/advanced still belong to CI after commit.
* `rust_release.py --weigh`, both `rust_smoke_archive.py --inspect` runs, resource 101, staged window/host byte comparisons against Cargo, all four SHA-256 sidecars and WinGet's x64 URL, digest and two silent switches passed. No size limit. WinGet still uses the per-user EXE and -Silent.
* `rust_legacy_bootstraps.py --dist build/dist/rust --ref v0.6.26 --ref v0.6.29-beta.3` accepted both archives for all 82 revisions. 64 use the compatibility entry and 18 the setup handover. All runtime command lines reached the proof core. The script also reported the existing installed-version reader limitation for 17 older revisions.

| Output | SHA-256 |
|---|---|
| Standard ZIP | `f6ad85371f7af4c4877fa70e9a6b2885f58c822613e75e896471cad2ffaa77b7` |
| Standard Setup | `84ad84b6f2bd5ebce100cda4c97dd291a4352cfc161ac690a4769beff1d748fe` |
| Advanced ZIP | `5f1fda8204b76059cfb82b0c76e4f6de5a133ecd2a17bce9e902dc1d607ad2a0` |
| Advanced Setup | `2f04734ca7a3b7307bda47b03b3111611597894ff7d279be6020e6e158f32032` |

* The Rust edition audit with --setups passed (a)–(h) except the unrun rebuild (e). The existing name allowances were used only in install.ps1, bootstrap.ps1, car_core.dll and codex-auto-resume.exe. The new GUI programs required no new exception.

## Test ledger and handoff

The 48 W4b rows cover the following checks. The v0.6.26 test files are untouched.

* `launcher_provenance`, `release_rust_payload`, `rust_release` now check Cargo provenance, workflow commands, both build trees, installed names, subsystems, resource contents, loader policy, imports, catalog equality and the bootstrap's required entries. The native carrier loader test exercises both real downloads with --loaded-modules in isolated folders on CI. It also changes one resource byte in a scratch copy and requires exit 43.
* `convergence` and `tooling_round2` still pin make_gui in release.yml. The same applies to `test_reproducible.BuildScriptTests`. These frozen assertions need maintainer amendments to target both Cargo builds and their file digests.
* All 29 `setup` rows still have their original checks. Build, handoff, silent, temporary-folder, damage and refusal cases call the new builder. The frozen BuildTests digest assertion needs ASCII in place of UTF-16LE. DllTests requires CLR and managed compression modules that native code does not use. The native tests require the real ZIP, Windows loader flags, no CLR import, and every planted DLL loaded only from System32. The source checks and CSC availability guards still target the retired implementation.
* Also frozen, `test_install_motion` intercepts csc and requires Setup.cs and InstallerWindow.cs. `test_installer_window` and `test_no_console_windows` assert /target:winexe in make_setup.py. Their release assertions need the native binary tests. Preserve the rendering tests for the pictures until W5.
* `edition_audit`, `edition_build`, both `release_size` rows and `advanced_page_standard` keep the historical builder checks. The Rust archive audit and weight report cover the actual payload. `review9_install`, `rust_compat_refresh`, `rust_edition_left`, `rust_install`, `rust_install_undo_state`, `rust_oldproof`, `rust_oldup`, `rust_updown` and `winget_manifests` retain their installation paths and public names.
* No local live window, hook, installer execution, registry acceptance or install/update/rollback run. Run the guarded loader and lifecycle checks, advanced peer navigation and live update/repair after the outstanding dispatch work. The main session owns the screenshots.

## Local test record

* Passed the targeted Cargo library tests in car-installer (12 carrier and start), car-tray (2 start), car-window (3 start) and car-adv-window (1 one-shot argument test). Both workspaces passed cargo fmt --all -- --check. The graph check in check_groundwork.py passed. The standard and advanced release builds used separate workspaces. For the advanced parser's debug unit test the Cargo target cache is shared.
* Passed the selected Python checks in test_launcher_provenance, test_rust_version_resources, test_edition_build, test_release_rust_payload, test_rust_release (LayoutTests, LinkedWindowTests and selected ImportTests), test_setup (SourceTests and ReleaseTests), test_rust_smoke_archive (ShapeTests, EnvironmentTests, CheckRuleTests and NoRegistrationWriterTests), test_winget_manifests, test_catalog_copies and test_korean. The final focused run of 75 tests passed. The wider run skipped the CI branch-name check locally. The longer test_rust_release run was stopped before completion. There is no separate test_rust_edition_audit module here.
* Confirmed failures in test_reproducible.BuildScriptTests.test_the_release_build_proves_both_editions_executables_twice, test_tooling_round2.StampedBuildTests.test_the_release_workflow_builds_both_editions_before_packing and test_convergence.EditionReleaseTests.test_both_editions_are_built_audited_and_checked_before_anything_is_kept. All three still require the C# workflow step. test_convergence.EditionReleaseTests.test_the_publish_job_reads_each_name_as_the_extraction_writes_it failed starting sed (0xC0000142). The publish step was unchanged.
* The other frozen cases above are from source review. No live result is claimed. CI still needs to run the native loader test and the full suite. The final installer build script change after the local Setup comparison was line wrapping for rustfmt.
