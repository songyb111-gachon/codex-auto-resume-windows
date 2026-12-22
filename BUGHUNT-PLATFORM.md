# Platform correctness review

## Review order

1. Recovery checks need the right files and can depend on the optional network check. Follow network observations and HTTP, then long and non-ASCII paths, links and replacement.
2. At startup and on settings changes, follow registry reads, managed values, persistence and log rotation. A wrong decision can survive a restart.
3. For a running watcher, follow waits, wakeups and local time. Check the times, counts and words shown by the tray, popup and card.
4. For interactive requests, follow the bridge, MCP and panel to the response. Check exports and the less frequent upgrade from legacy data.

Read the CORE, CONTROL and INSTALL findings and exclusions first. The review starts at b8603e708. Run Rust commands from `rust/` with Cargo offline. Each test is in its crate's `tests/bughunt_plat.rs`.

## Findings

### PLAT-1 · latent · LAN address lookups leave Winsock initialized

`rust/crates/car-platform/src/network.rs:134–160`, called from `advanced/rust/crates/car-adv/src/courier/api.rs:568`. Each call to list the PC's IPv4 addresses starts Winsock again. No return path balances that call. Three numeric loopback lookups left three successful cleanups available in a fresh test process. This measures references, not memory use. v0.6.26 `advanced/src/codex_auto_resume_advanced/courier/api.py:427` uses the socket module's existing startup for every getaddrinfo call.

`cargo test -j 2 -p car-platform --test bughunt_plat each_address_lookup_releases_its_winsock_reference -- --ignored` failed (3 versus 0).

### PLAT-2 · latent · A parent can change the share in an extended UNC path

`rust/crates/car-platform/src/paths.rs:84–86,131–143,262`. Normalization before try_realpath treats the extended UNC server and share as removable directories. For `\\?\UNC\server\share\..\other` the resulting path names share `other` instead of directory `other` on `share`. v0.6.26 uses Python path resolution. Windows ntpath.normpath keeps the share root, checked locally with CPython 3.13.15.

`cargo test -j 2 -p car-platform --test bughunt_plat an_extended_unc_parent_stops_at_the_share -- --ignored` failed (the share component vanished).

### PLAT-3 · a person sees it · A busy backup costs the most recent log history

`rust/crates/car-config/src/logbook.rs:366–381`. A reader holds watch.log.2 open without delete sharing at rollover. Moving .2 fails, deleting it fails and moving .1 onto it fails. The handler still deletes .1 and replaces it with the current log. Someone collecting diagnostics loses the newest backup even though it had no other copy. v0.6.26 `src/codex_auto_resume/logbook.py:49` uses RotatingFileHandler. Its first failed rename aborts rollover before touching .1.

`cargo test -j 2 -p car-config --test bughunt_plat a_busy_second_backup_preserves_the_first_backup -- --ignored` failed (.1 contained 1,000,000 bytes in place of 14).

### PLAT-4 · a person sees it · Reinstall leaves a damaged notification protocol incomplete

`rust/crates/car-bin/src/cli.rs:1665` calls `rust/crates/car-platform/src/startup.rs:274–285`. When the command survives but the parent key lacks its URL Protocol marker, install reports success without restoring the marker. The registration needed by the buttons in GUIDE lines 1175–1177 stays incomplete. v0.6.26 has the same early return in `src/codex_auto_resume/startup.py:299`.

`cargo test -j 2 -p car-platform --test bughunt_plat reinstall_restores_the_protocol_marker_when_the_command_survives -- --ignored` failed (NotFound).

### PLAT-5 · a person sees it · Turning notifications off can silently undo Observe only

`rust/crates/car-control/src/layer.rs:160–165`, `rust/crates/car-policy/src/settings/mod.rs:560,568–574`. One writer reads the settings for a notifications change. Before replacement another saves Observe only and reads it back as true. The first writer then replaces the entire file from its older snapshot. Both saves succeed but the next read permits recovery again. This conflicts with GUIDE lines 1241–1243. v0.6.26 `src/codex_auto_resume/settings.py:662–665` has the same read, merge and save sequence.

`cargo test -j 2 -p car-policy --test bughunt_plat changing_notifications_preserves_a_concurrent_observe_only_save -- --ignored` failed (Observe only reverted to false).

### PLAT-6 · a person sees it · The log tail joins lines separated by a single carriage return

`rust/crates/car-config/src/logbook.rs:247–260`, also used by `rust/crates/car-control/src/diagnostics.rs:686`. A log cut off after CR and then appended to can have mixed line endings. Asking for the last line returns the preceding entry too, with an embedded carriage return. v0.6.26 `src/codex_auto_resume/logbook.py:59–66` reads in universal newline mode, where CR alone ends a line.

`cargo test -j 2 -p car-config --test bughunt_plat a_cr_terminated_log_entry_does_not_leak_into_the_last_line -- --ignored` failed (`second\rthird` versus `third`).

### PLAT-7 · latent · Moving a readable file past MAX_PATH loses its identity

`rust/crates/car-platform/src/files.rs:43–48,80–84` passes the unprefixed name to CreateFileW. After moving a scratch file under two 120-character components (one Korean), std still read the same bytes but file_identity returned None. This prevents a batch stamp in `rust/crates/car-codex/src/source/batch.rs:196` and leaves the ledger comparing path spellings at `rust/crates/car-store/src/ledger.rs:225–229`. v0.6.26 uses os.path.samefile, which can identify long paths when Windows long paths are enabled for Python.

`cargo test -j 2 -p car-platform --test bughunt_plat a_long_name_still_identifies_the_same_file -- --ignored` failed (None versus the original volume and file index).

### PLAT-8 · a person sees it · Saving settings under a long home can fail after the temporary write

`rust/crates/car-platform/src/files.rs:52–62` passes both unprefixed names straight to MoveFileExW. In a deep config folder both files could be created and read, yet replacing settings.json failed with Windows error 3. The save at `rust/crates/car-policy/src/settings/mod.rs:560` then fails. This is a write failure independent of the identity probe in PLAT-7. v0.6.26 `src/codex_auto_resume/settings.py:634–660` uses os.replace under long-path-aware Python.

`cargo test -j 2 -p car-platform --test bughunt_plat a_settings_replacement_can_commit_in_a_long_home -- --ignored` failed (path not found).

## Suspected

- `rust/crates/car-platform/src/links.rs:56–74`. A long path may hide a junction from the check on a state or log directory. After std identifies a reparse point, the code opens its unprefixed name in the same way that failed in PLAT-7. A path error bypasses the directory listing fallback. Windows denied creation of the scratch junction, so I could not test this result.
- `rust/crates/car-control/src/diagnostics.rs:725–733`. A write failure after creating the final filename could leave a partial export. Retrying with that name would encounter the file-exists check at line 705. I did not force a disk-full condition or find a short-write stand-in for the concrete File.

## Coverage and limits

Traced the NLM flags, COM lifetime, LAN address lookup, WinHTTP target splitting, path normalization before realpath, link tag queries and log sharing flags. No remote share or live connectivity change.

Exercised log rotation with a real Windows sharing conflict in a temporary directory. Read the registry policy, environment and text size adapters.

Used FakeRegistry with only the command seeded. Checked the resulting key directly. Did not activate a notification or write the Windows registry.

Interleaved two settings updates at Os::replace on a scratch file, without scheduling threads. Reviewed the control caller, managed admission, typed coercion, damaged JSON and replacement. Compared car-platform and car-config with 8afc5b77d. The platform sources and log rotation were unchanged.

Compared keys and placeholder multiplicity for 1,389 English strings across 22 JSON catalogs. No differences found. Read fallback, embedding, age, percentage and local clock formatting, popup counts, task labels, notification hover and retirement, MCP request validation, panel timers and diagnostic log collection. Tested mixed endings on disk.

Compared the checkout's Python settings and managed modules (unchanged from v0.6.26) with Rust in a temporary test. All 74 defaults, 1,165 field inputs covering choices, numeric boundaries and malformed edits, 63 policy cases and three old-file examples matched. The policy cases compared codes and clamped values. A separate FakeRegistry probe passed for denied machine and user reads, a QWORD ceiling, CODEX_HOME and text size. Removed both temporary probes.

The long-name tests exercise the Windows adapters in the test executable. Checked the reference operations with local CPython 3.13.15. A 373-character path kept the file identity. A sharing violation aborted Python rollover with error 32 and left .1 intact. The mixed-ending tail was just the last line.

Python os.replace succeeded on a 384-character destination for PLAT-8. The Rust settings adapter delegates to the tested function at `rust/crates/car-control/src/host.rs:415–416`. I did not run the bundled Python or a shipped executable.

Sampled process termination and job adoption, mutex and event waits, resume registration, shortcut timeouts, preferred language and font selection, brand light states, bridge request validation and legacy argument matching and launch. No source changes since 8afc5b77d in car-surface, car-legacy or car-control/src/mcp.

All eight reproductions failed together with `cargo test -j 2 -p car-platform -p car-config -p car-policy --test bughunt_plat --no-fail-fast -- --ignored --test-threads=1`. All eight were ignored in normal runs. The five existing integration targets covering settings and registry types, the car-words library tests and test_korean.MappingTests passed.

I did not exercise a real installation, live registry, remote network, desktop or Codex session. No end-to-end bridge or MCP runs, old database conversions, DST or sleep transitions, blocked child processes, prolonged resource measurements or full CI suites. Catalog checks do not assess natural grammar or visual layout.
