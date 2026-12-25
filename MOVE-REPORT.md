# Source folder migration rehearsal

## First-move CI follow-up at 4b1289e14

The input comparison uses `8dcfbfc4b`, the parent of the first rename commit. The Rustdiff shim now finds the repository from its own file, finds each workspace from the repository, and gives the native process that same repository. The native stub uses repository markers for its fallback. The four manifest-root climbs in `bridge_set_aside.rs`, `outside_seams.rs`, `twin_edition_from.rs` and `twin_machine/mod.rs` already climb four levels from the crate and reach the repository. The advanced stub follows the same repository discovery. The Dashboard reopen test reads the actual installer through an include checked by the compiler. The car-ui render test's catalog lookup joins its locale path below the source root.

The partial settings-window fixtures already copy `src/gui` and the advanced fixture already removes `src/advanced` from its standard-only copy. The build rewriter also moves the paths used by fixture copies and creates the relocated script directory in the release workflow's executable fixture. The advanced page, anchor rule, saved-account and steer tests reach their original source files. The GUI progress tests keep their source checks and use the relocated roots in the arguments to their text reader.

Direct fixture comparisons matched 96 inputs for `test_edition_window.copy_window`, 428 for `test_edition_build.standard_sources`, and 447 for `editions.overlay` in all three trees. The source-copy step of `make_screenshots.scratch_installation` matched 276 tracked files in all three trees. The standard builder fixture excludes the build-tool subtree from its broad scripts copy and still copies its named tools explicitly. The slash-command and conversation-injection checks keep their original core and advanced source sets. The document-character and screenshot audit checks keep the relocated Rust Markdown outside their original publication scopes. The Rust hook source check matched 882 reads after its existing filter removed the relocated Markdown records.

Two raw source selectors still widen. `tests/test_engine.py`, `test_T01_latest_turn_id_is_gone_from_the_source`, uses `Path(SRC).rglob("*.py")`. `tests/test_correlation.py`, `test_T01_latest_turn_id_is_gone_from_src`, uses `SRC.rglob("*.py")`. Their original iterables correspond to `source_tree.sources(ROOT, "src", "*.py")`, with the repository root derived from each file. Both are in the byte-for-byte v0.6.10 neutral list. Their selector edits need an amendment to that separate hold.

The release listing and the PowerShell reproducibility step now agree on `build/advanced/CodexAutoResumeSettings.exe`. The reproducibility check holds both passes to the same checkout-relative names. The second move relocates dot-relative tool commands in the release and Rust jobs, including the escaped spelling in their Python guard. Their executable output paths stay under `build/`. The wire check applies the source-path substitutions and the render tool's new path to the historical consumer test, then checks the original bridge golden bytes. The network allow-list keeps standard paths from granting an advanced exception. The date scanner's planted files use the relocated shape, and the document-character plant contains one carriage return. The screenshot input check retains the original bridge package scope, and its audit snapshots the same 297 publication paths. The stand-alone smoke guard reads the same 383 repository files, including the relocated GUI.

The no-window failure-list run exercised 109 cases on standard and 110 on advanced. Both runs had two junction skips and the same four failures as the pre-move checkout, one each in the stopping-watcher bridge, official-engine setup, downgrade wait, and late watcher mutex cases. The separate bundled-data test passed with a directory-placement stand-in because the sandbox denied junction creation. Calling `overlay_root` with that stand-in matched 4,027 tracked pre-move placements and accounted for eight added development files. A replacement data file resolved to its own scratch bytes and left the other placements intact. Run `python tests/migration/overlay_proof.py --before <unmoved> --current <source-layout> --rehearsed <build-layout> --scratch <scratch-folder>` to repeat it. The 11 compiler and PE-resource tests in `test_edition_window` passed in each Python lane with a stand-in for the Rust MCP launcher file that the fixture lists.

The picture-input probe ran the digest readers with a fixed advanced bridge envelope and without rendering. Across the old, current and build-rehearsed trees, it measured 97 distinct still inputs, 80 advanced-shot inputs, 102 motion inputs and 42 installer-motion inputs. Each set and each manifest's input keys matched after mapping the paths. Source byte digests changed where recorded inputs changed. The picture files and manifests are for the maintainer's regeneration.

Run `python tests/migration/scope_audit.py <checkout> --paths --output <file>` for the per-site inventory of computed Python paths, partial copies, Rust path expressions and shell operands. The current inventory lists 1,919 Python paths, 163 copy sources, 304 Rust path expressions and 65 shell operands. The 223 Rust include and manifest-relative targets that resolve statically all exist. The shell operands refer to edition values, scratch downloads, unchanged output paths, installed settings and the workspace or tool paths. The installer scripts' `$PSScriptRoot` relationships describe the archive, and the bootstrap reads `scripts/release.json` beside itself. The build script's repository climb is adjusted in the second move. The Windows executable listing is held by the fixture and the archived source byte comparison.

Run `python tests/migration/scope_audit.py <checkout> --before <unmoved-checkout> --decide --output <file>` to list the selectors decided by their roots, the remaining selectors and older sites that no longer have a corresponding enumeration. The static pass compares concrete Git pathspec results and tracked filesystem selections in both trees, recognizes scratch roots, and checks the full relative subtree when the glob pattern is dynamic. Python AST walks and docstring mentions are outside the file-enumeration count. The full build check also records audited reads and treats an unproved removed selector as an open item.

The new rehearsal produced 113 renames, 446 rewrites and 175 second-move frozen receipts. Its archive lists and installer bytes matched, and the builders opened the same 475 tracked inputs. The four archive shapes contain 329, 501, 63 and 88 files in Python standard, Python advanced, Rust standard and Rust advanced order. The 45 migration unit tests and 32 targeted release, source and workflow tests per Python lane passed. The build check ran 442 tests with one PyYAML skip, including the 984-file frozen gate. Both Rust workspaces passed offline metadata, formatting and all-target checks. Groundwork and the C# window, host and setup builds also passed. The rewritten fixture ran the release job's PowerShell block, and the historical wire pin accepted the documented path substitutions. The new fast-check manifest test has no counterpart on the unmoved tip. Calling the same manifest selector from both versions of `fastcheck.WORKSPACE` matched all 21 crate manifests, and their shared fast-check test read the same workflow file.

The read comparison matched 47 reviewed groups. The classifier settled 427 selectors by their roots or matched tracked candidates and accounts for every removed selector. It leaves 253 sites undetermined across 158 files. These are 37 sites in scripts, 43 in relocated source and advanced tests, 81 in the Rustdiff harness, and 92 in the other tests. The build check keeps the gate open and writes the exact filenames, lines and raw candidate differences to `build/cache/build-layout-read-proof.json`. This includes the two v0.6.10 scans above and selectors whose roots need runtime arguments or fixtures outside the audited groups. The proxy cases that run the built stubs and the generated GitHub release and branch views need their CI lanes. Picture regeneration and live GUI acceptance belong to the maintainer's desktop run.

## Installer and build tools

The December 25 decisions allow read-preserving changes to frozen tests and combine the build tools with `scripts/`. The first-stage `source_scope_followup` ledger pins the old and edited test bytes under the maintainer's exact words. The substantial migration implementation and its tests live under `tests/migration/`. The entry points in `scripts/` are small forwarders, so the implementation stays outside the shipped-source scans.

Run from the moved source checkout after committing the first-stage scope changes. The unmoved input is a read-only checkout of the same source tip. A clean snapshot of `D:/car-v0629` avoids enumerating old temporary build directories during the comparison.

```powershell
python scripts/move_sources.py --step build-migrate --dry-run
python scripts/move_sources.py --step build-migrate --unmoved D:/car-v0629
```

The dry run lists the renames and rewrites without applying them. The real command stages only the renames, leaves the rewrites unstaged, and checks format, packaging, Rust and source reads. To commit the stages apart, use this sequence. Run the two commits only after reviewing their respective diffs.

```powershell
$baseline = (git rev-parse HEAD).Trim()
python scripts/move_sources.py --step build-move
git diff --cached --stat
# Commit just the staged renames.
python scripts/move_sources.py --step build-rewrite --baseline $baseline
python scripts/move_sources.py --step build-check --baseline $baseline --unmoved D:/car-v0629
# Review, stage and commit the rewrite.
```

`build/setup/` goes to `src/setup/window/`, `build/install/` to `src/setup/python/`, and `build/rust_install/` to `src/setup/rust/`. All remaining tracked build tools go to `scripts/build/`. The `build/` output root, published scripts, installed archive paths and the published advanced compatibility data retain their addresses. A search of all 70 local release tags from `v0.6.5` through `v0.6.29-beta.2` found no literal published `main/build/` URL. The community workflows select the tool available in the main checkout they actually run. Historical `git show` paths keep the spelling of their revision.

The scratch run staged 113 pure renames and replayed 452 unstaged edits, including updated rules, translation digests and the ledger's 175 frozen amendments for the second move. Its four archive lists matched exactly, with Python standard and advanced at 329 and 501 entries and Rust standard and advanced at 63 and 88. The installer sources, staged entries copied from build sources, and 475 distinct tracked inputs opened during archive staging matched. The configuration proof matched Git attributes for all 4,033 inputs, seven output ignore probes, 48 tracked Markdown files and the 18 Korean documents selected by promotion. The workflows have no push path filters, Dependabot targets the repository root, and the tree has no CODEOWNERS.

The first-stage audit matched seventeen source-check groups against a clean checkout of the exact unmoved `D:/car-v0629` revision. In particular it retained `src/auto_resume.py`, restored the privacy, source, encoding and advanced hook scans, and kept the build-output directories out of disk walks. The audit ignores traceback line lookups and records the rollout scripts separately from shipped files. The ledger records 18 frozen amendments, including the stamp fixture's references to its relocated GUI sources. The interrupted branch contributed the scoped source readers and fixture fixes. Its tool deletions, ledger replacement and machine-local artifact were left out.

The first-stage frozen gate replayed all ten original read audits and passed against all 984 frozen files. The 52-test run also passed the privacy and bare-host suites, the shipped-import check in `test_no_console_windows`, the standard spelling check in `test_edition`, and repository hygiene. The later stamp fixture passed its separate check. All 36 migration unit tests passed.

Both moved Rust workspaces passed offline metadata, `cargo check --locked --offline --workspace --all-targets` and package-by-package format checks. The long scratch path exceeds Windows's command length when whole-workspace rustfmt passes every source in one call. `check_groundwork.py` passed for 18 standard crates and 3 advanced. The in-box C# compiler built the standard window and host and the advanced window from a source fixture that omits the optional Rust launcher build. Both setup executables compiled from the relocated setup sources and carried the fixture ZIP byte for byte.

The diagnostic test runs exposed stale tooling fixtures and selectors, the release filter for the new tools directory, variable-based tool imports and reads, and the exact commands pinned by the community workflow privilege tests. The revised workflow checks pin the two same-checkout tool paths and the single Python invocation in each token-free step. Privacy scans filter `scripts/build/` only from the old `scripts/` selectors and keep the explicitly selected plugin JSON. The unread-keys scan keeps the build tools outside its shipped-source search. The platform diagnostic also failed on the unmoved checkout, where Windows returns different empty machine values through its two APIs.

The rehearsal at `52d3ab696` completed 433 structure tests with one PyYAML skip. Its 33-test rerun passed, including the 984-file frozen gate with all ten previously recorded read audits, the C# compile-list checks, and the community workflow privilege checks. All 25 selected audit groups had equal read sets for existing source files, including the C# compile-list check at 850 paths. That enumeration inventory had 994 unmeasured sites across 410 files. The follow-up above records the updated read audit and its remaining coverage.

## How to run it

Use Python 3.14 and the pinned Rust toolchain from a clean bilingual checkout containing the tool. Run the preview first, then drop `--dry-run` to apply the move.

```powershell
python scripts/move_sources.py --compat keep --step migrate --dry-run
python scripts/move_sources.py --compat keep --step migrate
```

The preview checks the move inventory, rewrite anchors, original amendment ledger and permitted frozen diffs without running tests or builds. The real command measures the baseline, plans the rewrite, stages the renames, writes the unstaged rewrites, formats each Rust package and reviews the Korean digests. It compares the four archive file lists, proves the frozen files, checks both Rust workspaces offline and runs the local structure suite. It stops at the first failed phase. On success, review and commit the staged renames, then stage and commit the rewrites separately. The tool makes no commits. If validation fails after the move, the index retains the renames and the worktree retains the attempted rewrite for inspection. The rehearsal tip stopped at the existing repeat-coverage failure described below.

The standards documents preserve their existing Markdown hard breaks. Review whitespace with the ordinary check elsewhere and disable only the end-of-line space warning for those two files.

```powershell
git diff --check -- . ':(exclude)docs/STANDARDS.md' ':(exclude)docs/STANDARDS.ko.md'
git -c core.whitespace=-blank-at-eol diff --check -- docs/STANDARDS.md docs/STANDARDS.ko.md
```

New tracked files and ordinary repository-relative path spellings are handled from the checkout inventory. The original ledger judge must accept any later test amendments on the starting tip. A changed rewrite anchor, different payload, broader frozen change, or untracked content inside the source roots stops the run. Review new computed paths if the local checks do not exercise them. Use a fresh checkout if the roots contain ignored build outputs. The December 22 decisions still cover only path spellings, the ten named readers, the `srcscan` helper exception and both standards documents.

## v0.6.29 rehearsal at 8e933f6fd

The pre-move checkout contains 4,004 tracked paths and 324 existing amended entries. No original rewrite anchor failed on this tip. The keep variant retains precisely `advanced/compat/codex_compat_advanced.json` at its published location. The five Rust records move to `docs/rust/`, including `GROUNDWORK.md`, `PYWORD-AUDIT.md` and `RELEASE-TESTS.md`.

| Path users reviewed | Handling |
| --- | --- |
| `rust.yml` fast-check matrix and package DLL checks | Keep the three part names, edition arguments and artifact names. Relocate working directories, the standard-workspace shell comparison and checkout-root DLL variables. |
| `rust-durations.yml`, `test_fastcheck_parts.py`, `.codex-plugin`, Dependabot | Duration artifacts and part counts, job identifiers and the Actions root directory are logical names. The plugin manifest's release versions remain values. Location-bearing references follow the ordinary source rules. |
| `fastcheck.py`, `tick_time.py`, repeat tools and C# source lists | Repository-root joins follow `src/`; move the bare standard repeat workspace tuple as well. The retained compatibility file and scratch installation paths retain their spelling. |
| `car-ui`, `car-platform/src/ui` and `record_looks.py` | Preserve crate-local fixture paths, including `car-ui/tests/data` and the `include_str!` inputs. Adjust moved Python readers' repository-root depth, the recorder's crate output path and the C# source scan. The rehearsal does not run the picture recorder or any desktop test. |
| `rustscan` consumers and file-keyed data | Relocate workspace roots and keys in length budgets, durations, window/repeat metadata and Rust ledgers. Core Python scans continue to exclude all three newly nested trees; Git and tree listings must find their expected source roots. |
| `intended.json`, audit records, skills and configuration | Rewrite recognized path spellings in the original text, preserving whitespace, escapes, numbers and record order. Historical readers still request paths from the revision they read. |

The 21,734,025-byte `intended.json` needed no replacement on this tip. Its original and moved Git blob IDs both equal `d2eb9e40caf3876a2b2e5bc78d1559b7b52316f8`. The keep rehearsal staged equal archive file lists for Python standard/advanced (329/501) and Rust standard/advanced (63/88). Both standard lists exclude the advanced package, compatibility data and repository source paths. The Python staging uses the pinned runtime file list. Both builders use the existing Rust release stand-ins for compiled files in this comparison. The 12 English documents named by the rewrite received their Korean digest review.

The staged index has 1,970 pure renames with zero insertions or deletions. Both moved workspaces passed `cargo metadata --locked --offline` and `cargo check --locked --offline --workspace`. An early isolated-home probe prompted rustup to try a toolchain sync, and the sandbox blocked the lookup. The driver now uses the installed toolchain and crate cache with automatic installation disabled. The `car-ui` and `car-platform` `--all-targets` check with the access-probe feature passed too. The extra whole-standard-workspace `--all-targets` check hit the `car-engine` integration fixture's `Store` implementation (`records_in` versus required `records_where`). The same two compiler errors reproduced on the unmoved checkout. Workspace-wide `cargo fmt` also hit Windows error 206 in a longer scratch path. The formatter now takes the exact packages from offline metadata and formats them separately.

The initial Python group ran 366 checks, including the then-current tool tests and the complete split-run discovery. Four Rust I15 cases reported long-file findings. The workflow YAML parser case skipped because PyYAML is unavailable in the local interpreter. All remaining cases passed, including the fast-check job partition, workflow privilege checks, Python/Rust lane shape, Korean files and repository hygiene. All 29 current tool unit tests passed, including the failing-child diagnostic check. An additional group ran 68 GUI-source, repeat, refresh-workflow and generated-gate checks. Only the repeat coverage case failed. Both layouts report the missing `rust-thread` answer for `car-platform/src/ui/access/probe/reader.rs | start | spawn_deep`. The final one-command run finished both offline workspace checks and then exited 1 at that repeat failure, after 218 structure checks with the same YAML skip. The dry run passed and left the checkout clean.

The four I15 failures reproduced on a fresh, unmoved checkout at `8e933f6fd`: both `SafetyScansAndSizesTests` methods and `ShownToFail.test_i15_a_listed_file_that_shrank_passes_and_is_told_to_lower_its_pin` and `test_i15_a_new_file_over_700_lines`. The common findings are `fleet.rs` 1,660/1,605, `cli.rs` 2,316/2,305, `actions.rs` 1,066/1,058, `settings/mod.rs` 803/700 without a pin, and `checkup.rs` 1,166/1,143. The line ceilings and assertions stay intact. These are source-tip findings for the maintainer, outside the folder-move approvals.

The proof covered 984 frozen files, with 531 unchanged, 435 path-only, ten same-reads, one released-helper amendment, six retired, one no-verdict dealing file and zero failures or judge problems. All 324 prior amendment entries and the preceding ledger sections remained identical. All ten recorded read sets matched, including the unchanged 600-input privacy scan with its pre-existing bare-host assertion failure. Both standards documents passed the reversible byte check. `tests/data/durations.json` retains the existing no-verdict classification for CI scheduling estimates.

GitHub still needs to judge the packaged DLL probes, split fast-check jobs, artifact handoffs, and generated main/ko views. The real release builds, executable stamps and runtime bytes, GUI acceptance and rustdiff need their own runs. The local archive comparison exercises both builders' staging paths with pinned runtime names and executable stand-ins.

All four detached rehearsal worktrees and the 21 logs and evidence files were removed. Automatic approval review rejected recursive cleanup of five `car-v0629-move-final-*` staging and test directories in `build/cache/car-v0629-move-scratch/.proof` with `approval request failed`. The existing scratch clone and those ignored directories remain.

## Earlier rehearsals and the December 22 decisions

Use the commands at the top for v0.6.29. The sequences below record how the previous candidates were rehearsed.

### Maintainer decisions of 2026-12-22 (published v0.6.28)

The maintainer accepted the recommended scope changes for the ten files listed in the prior report, and path spelling changes in both standards documents. The old v0.6.26 amendment digests stay intact. Eight of the ten files already have substantive, authenticated amendments, so the comparison begins with their approved pre-move bytes; two begin with the tag bytes. The new same-reads kind derives the expected syntax tree from the exact anchored path-computation rules and compares every resulting byte and AST node. The v0.6.10 helper gate adds a dated module amendment for `srcscan` with the generated digest. The existing scenario amendments still apply. The standards exception authenticates both original document digests, then applies the same reversible path-only judge on the actual text. No marker is added to either document.

Run from the real release-tip checkout containing the migration tool, with Python 3.14 and Cargo available. Keep the evidence file outside the tracked tree, in the ignored build cache.

```powershell
$baseline = git rev-parse HEAD
$evidence = Join-Path (Get-Location) 'build/cache/move-read-evidence.json'
New-Item -ItemType Directory -Force (Split-Path $evidence) | Out-Null
python scripts/move_sources.py --compat keep --step measure --read-evidence $evidence
python scripts/move_sources.py --compat keep --step move --dry-run
python scripts/move_sources.py --compat keep --step move
git diff --cached --stat
git commit -m "Move source trees under src"
python scripts/move_sources.py --compat keep --step rewrite --baseline $baseline --read-evidence $evidence --dry-run
python scripts/move_sources.py --compat keep --step rewrite --baseline $baseline --read-evidence $evidence
python scripts/ko_sync.py --reviewed docs/BRAND.md docs/CHANGELOG.md docs/COMPARISON.md docs/CONTRIBUTING.md docs/EDITIONS.md docs/FEATURE_MATRIX.md docs/GUIDE.md docs/ROADMAP.md docs/SECURITY.md docs/STANDARDS.md docs/VERIFY.md
python scripts/move_sources.py --compat keep --step proof --baseline $baseline
git diff --check
git add -A
git commit -m "Update source paths and prove the frozen amendments"
```

Measure must run on the clean original checkout. Each `READS` line gives the number of distinct tracked repository inputs for the selected source-reading test class and its assertion failures. The baseline JSON includes the revision, case counts, skip counts, enumeration audit event counts and targets, file names and SHA-256 digests. Rewrite checks the decision's exact ten-file set and prints provisional same-reads entries, the generated gate and ledger, both FORMAT operations, and the translation command. Use its actual translation list if the tip has changed. Proof independently runs the cases on the moved tree and compares the canonical file sets, their digests and case outcomes; a missing or added input fails. The gate runs the same comparison. The audit traces explicit read opens of tracked repository files and accounts for Git archive members and successful tagged blob reads. Enumeration targets are diagnostic evidence, since a narrowed walk may traverse a different set of directories to open the same files. Python import machinery and temporary homes are outside the explicit source-read set. The source-reading classes are selected to exercise the actual changed path computations without opening a window or starting an installed product. The version-picker cases cover the released revisions and the current checkout. Full-module checks remain separate. The unit plants exercise the comparator with both fewer and extra actual file opens in separate worker interpreters.

`tests/data/durations.json` retains its existing no-verdict classification: elapsed-time estimates deal CI parts and are not test expectations. Reclassifying the dealing file would require a different decision. The earlier report below describes the unapproved rehearsal and its historical counts; these dated decisions supersede its pending approvals.

### Fresh rehearsal after the reboot

Both local clone attempts were refused (`Could not read from remote repository`). A fresh detached checkout of the existing scratch clone's object store was created at exactly `0bce2d6d1` with clean status, without reusing the partially moved checkout or its audit JSON. The baseline audit ran 35 cases with zero skips. The distinct input counts, in the decision's order, were 251, 575, 255, 600, 522, 517, 293, 277, 1,035 (including revision-qualified archive members), and 61 (including both current and tagged schema reads). The bare-host assertion already failed on the baseline, because the migration tool's source names Rust files and code identifiers that its scanner treats as host names. All other baseline audit cases passed.

The fresh move and rewrite completed, including rustfmt in both workspaces and the printed Korean review command for 11 document pairs. The provisional counts were 984 frozen files, 531 unchanged, 435 path-only, ten same-reads pending the moved audit, one released-helper gate, six absent retired files, one no-verdict dealing file, zero unclassified differences. Direct JSON comparison confirmed all old ledger sections unchanged, including the 322 amendment digests. Both `cargo metadata --locked --offline` commands succeeded. The initial 20 tool unit tests passed on Python 3.14.7, including the real file-open plants, assertion and expected-value plants, and the changed standards word. The source-read guard authenticates all ten ASTs and recorded input digests before replaying any case.

The first structural run (152 tests, one failure, one local branch-name skip) found a hygiene problem in the new enumeration metadata: an advanced fixture's temporary `home/config` paths under the ignored build cache were written into the generated ledger. The rule now records only traversal targets in the tracked path inventory, plus glob patterns rooted there. Gate generation also filters previously recorded enumeration metadata with that same rule. This preserves the source-read sets and their digests, while keeping temporary paths out of the repository. A plant holds that filter; all 21 tool tests passed after the change. The 24 generated gate shape and judge cases passed, including the new plants. The advanced lane's complete schema-v8 module passed all 15 tests.

The independent moved-tree proof completed with all ten read sets equal to their baseline sets, identical case and skip counts and identical assertion-failure identities. Both documents passed. Its final line was `Frozen: 984 {'path-only': 435, 'unchanged': 531, 'absent': 6, 'same-reads': 10, 'no verdict': 1, 'released-helper': 1, 'fail': 0} path judge problems 0`. The bare-host failure was present in both measurements; the source reader still covered 600 inputs.

The enumeration fix was regenerated from the original moved index and the same measured evidence, using `generate_gate` itself. The generated helper and tag-gate bytes compared identical, all original ledger sections compared identical, and only the new ledger metadata needed rewriting. Every recorded enumeration target then belonged to the repository inventory; the ten read-set digests stayed the same.

Direct diff inspection of the ten files found only the package-root computation in the `assertIn` call and relocated source-path literals in the privacy and remote-debug assertions. No assertion method, other expected value, failure wording or test name changed. The English and Korean standards have thirteen and ten changed lines respectively; the reversible path-only proof passed both.

The structural group ran `test_korean`, `test_repo_hygiene`, `test_srcscan`, `test_layers`, `test_sizes`, `test_names`, `test_ports`, `test_stack`, and `test_rust_structure`. After the metadata fix, the entire hygiene module and the initially skipped Korean branch-language case were rerun with `CODEX_AR_TREE=dev`: all eight passed. The other 150 cases of the initial structural run had passed already.

Six installer-driving version-picker cases failed in the moved checkout, and all six reproduced on a separate clean `0bce2d6d1` baseline checkout. The fixture's mocked archive was verified, then the bootstrap returned 1 with `Access to a CIM resource was not available to the client`, before the installer could run. These are `test_a_newer_release_is_installed_checked_against_its_pin`, `test_a_state_already_old_enough_is_not_said_to_be_converted`, `test_an_edition_change_tells_the_installer_it_was_asked_for`, `test_an_installer_that_fails_says_no_installed_line`, `test_an_older_version_is_installed_after_the_state_is_converted`, and `test_the_checks_own_pre_release_is_checked_against_its_published_checksum`. The bootstrap diff is source-path comments only. The sandbox's CIM access is the blocker; the assertions and actual installer-driving tests stay as they were.

The complete standard behavioral group (`test_compat_surfaces`, `test_privacy_bare_hosts`, `test_remote_debug_off`, `test_release_list_bound`, `test_source`, `test_gui_v0623_days`, `test_version_picker`, `test_released_calls`) ran 251 tests with seven failures and no skips. The six CIM failures above and the baseline `test_no_shipped_file_names_a_host_the_product_has_no_reason_to` account for all seven. The latter reported exactly the same six tokens before and after: `car-core-stub.rs`, `mod.rs`, `parent.parts`, `ratchet.rs`, `build.rs`, `check.rs` in the migration scripts. All remaining 244 cases passed, including all four released-call checks and the complete version-picker source/selection/read cases. The GUI-days module uses offscreen and fake-window objects for its checks; no desktop window or capture was used.

The full final `test_tag_amendments` run replayed all ten audited read sets on the regenerated ledger. Twenty-seven of 28 cases passed, including `test_every_tag_file_is_the_tags_devs_or_on_the_list`. The sole error was the history walk's existing 300-second `git log --diff-merges=remerge` timeout. Its exact test method was rerun alone with the same ledger and tag, without repeating the completed source-read setup, and passed in 185.703 seconds. Every gate check has therefore passed. The check and its timeout are unchanged.

The rehearsal checks the bilingual source tree on Windows with Python 3.14.7 and the pinned Rust toolchain. The generated main/ko views, installer execution in the restricted CIM environment, release builds, GUI acceptance and Bash-only checks still require verification. The live read-set replay is tied to the migration's source inventory; additions to that inventory in later development can change the recorded sets. The audit covers the selected source-reading cases, while native child process I/O and Python import machinery remain outside its scope.

Both fresh detached worktrees and the two interrupted pre-reboot decision worktrees were removed. The automatic approval review refused removal of the remaining `decision-*` logs, evidence and temporary directories under the ignored scratch cache's `.proof` directory. The pre-existing scratch clone remains.

## Trial CI 50897580064 follow-up

The trial moved c161a6872 in d3246f983 and rewrote it in 2357b3f2f. The 31 failed jobs were inspected from the available saved logs under `build/cache/ci-50897580064/`. The fixes remain rules in the migration tool. The trial worktree was read only.

- Rust fmt: the longer include and path attributes, and the source-tree detection's expressions, require rustfmt. The rewrite runs `cargo fmt` in each relocated workspace. Using `--all` also visits path dependencies and exceeded Windows' command line length in the long scratch checkout; ordinary workspace fmt succeeded. No frozen tag files are Rust workspace compilation units, so the byte-level frozen proof continues to judge its original scope.
- Rust CI artifacts: the shared upload ancestor moved from the repository root to `src`. Both Rust workflows now download their respective build artifacts into `src`, including the main-view lanes. The ko sync selects its destination from the actual staged checkout (`hashFiles` on the workspace manifest), so an older main commit still receives the old artifact layout. The corresponding path assertions are rewritten, and the groundwork condition compares the new matrix workspace value. The log shows `test_hook_launcher.py` missing the built advanced executable in the core lanes; the corrected artifact layout needs CI confirmation. The locally run groundwork check passed (17 standard crates, 3 advanced crates).
- Installer: `test_rust_install` opens the fixed v0.6.26 advanced package at the old tag path. The four additional function differences in the trial were comment-only source references in `build/rust_install/install.ps1`. Preserve that installed script's bytes exactly; the candidate already has precisely the six expected changed functions. The Python install script can still have its current source references migrated.
- Historical readers: refguard/private-temp failures were caused by `advref` requesting the relocated path from old tags. Its archive and extracted package paths now follow the requested revision; the same applies to report fixtures, full reference trees, covariance checks, historical C# compiler inputs, older advanced schema readers, version-picker tagged schema and the vocabulary exporter. Fixed older-tag readers retain their original paths. `check_rebuild.sh` selects its workspace prefix from the ref's tree. Source consumers whose paths never moved keep their old rules. The audit inspected git archive/show/ls-tree/cat-file/grep uses and direct tagged path references throughout the tracked source tree. Two additional frozen tests (`advanced/tests/test_advanced_schema_v8.py`, `tests/test_version_picker.py`) need substantive approval for their dynamic revision lookup; they remain outside the path-only ledger.
- Vocab exporter: the parent archives the core package and the requested revision's advanced source, avoiding the newly nested Rust, GUI and test trees. Its isolated child chooses the extracted advanced location. The advanced vocabularies were previously empty because the child still searched the old location. The inline parent-index GUI path of `test_advanced_page_arming` now receives the added source level; its window-driving class is left to CI.
- Picture manifests: the screenshots manifest's `gui/app.manifest` input key becomes `src/gui/app.manifest`; its digest and all image digests remain unchanged. The advanced shots manifest has composite inputs keyed by shot/locale, not individual source path keys. In the trial, normalized text bytes differ for 15 of 44 standard compile-list C# inputs, 8 of 30 advanced compile-list inputs, and all three generator code files `build/advanced_shots.py`, `build/motion_window.py`, `build/make_screenshots.py`. The composite includes source path names as well as those bytes. Thus changing ordinary path text alone changes the composite digest even if a rendered picture looks the same. The four direct screenshot inputs with changed normalized bytes are `build/capture_window.ps1`, `build/motion_window.py`, `build/make_gui.ps1` and `build/make_screenshots.py`. The moved manifest file itself has equal bytes and retains its digest. All four manifests retain their image entries. The 16 stale-input failures require a picture pass by the maintainer, since moving keys cannot recover the old composite digest. Keep their recorded hashes and images; the maintainer's picture pass must decide the new input evidence. No picture was generated or captured.

Scratch verification uses the local c161a6872 objects, the complete move/rewrite and printed Korean review command. The existing, already committed trial revision serves as scratch HEAD for archive readers that explicitly read HEAD; no new commit was created. The rewrite printed 1,010 changed tracked files before formatting and gate generation, then FORMAT src/rust and FORMAT src/advanced/rust. The final generated ledger preserves the prior amendments and authorizes only 435 reversible changes: 984 frozen files, 532 unchanged, 435 path-only, 10 substantive differences, six retired, one no verdict. The standalone proof reports zero path-judge problems and exits 1 for the substantive changes. The old v0.6.10 srcscan decision also remains outstanding.
Local outcomes (Python 3.14.7): 17 migration tool tests pass. The revision probe extracted core, advanced package, report fixtures, installed-layout source and schema archive from both v0.6.26 and the relocated trial HEAD. The advanced vocabulary module passed all six tests; the additional installer shape, version-picker and small old/new vocab fixture checks passed all eight tests. The initial combined standard run ran 57 tests: the installer comparison failure was fixed and retested, the amendment gate rejected the ten unapproved files, and its history walk timed out at the existing 300-second limit under concurrent compilation, then passed alone in 235.855s after both compilations finished. All refguard/private-temp and Rust workflow artifact assertion cases in that run passed. Both `cargo fmt --check` and both `cargo clippy --offline --locked --workspace --all-targets -- -D warnings` returned zero. The build-only cargo test --offline --locked --workspace --no-run also returned zero in both workspaces (17m43s advanced, 18m02s standard); no compiled test executable was run. The detached rehearsal worktree was removed. Automatic approval review refused removal of this run's ci-* logs and temporary directories in the ignored scratch cache; the pre-existing scratch clone and those artifacts remain.
### Additional substantive frozen changes requiring a decision

The original eight approvals remain outstanding. The revision-aware changes below preserve historical archive and tagged-schema reads, and add two genuine code changes which cannot be listed under path-only.

```diff
diff --git a/src/advanced/tests/test_advanced_schema_v8.py b/src/advanced/tests/test_advanced_schema_v8.py
index d7ec34e80..d1e626e7b 100644
--- a/src/advanced/tests/test_advanced_schema_v8.py
+++ b/src/advanced/tests/test_advanced_schema_v8.py
@@ -6 +6 @@ as it is, while v0.6.16's, which reads no mark, refuses it and writes nothing.
-    CODEX_AR_EDITION=advanced PYTHONPATH="src;advanced/src" python -m unittest discover -s advanced/tests
+    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src" python -m unittest discover -s src/advanced/tests
@@ -33 +33,3 @@ from codex_auto_resume_advanced.vocabulary import (Actor, ArmingState, PromptRea
-ROOT = Path(__file__).resolve().parents[2]
+ROOT = Path(__file__).resolve().parents[3]
+sys.path.insert(0, str(ROOT / "scripts"))
+from move_sources import revision_path
@@ -393 +395 @@ class OlderReleaseTests(V8Case):
-                                  "src/codex_auto_resume", "advanced/src/codex_auto_resume_advanced"],
+                                  "src/codex_auto_resume", revision_path(ROOT, ref, "advanced/src/codex_auto_resume_advanced", missing_ok=True)],
@@ -406 +408 @@ class OlderReleaseTests(V8Case):
-                              str(tree / "advanced" / "src")], capture_output=True, encoding="utf-8", errors="replace", timeout=120,
+                              str(tree / revision_path(ROOT, ref, "advanced/src"))], capture_output=True, encoding="utf-8", errors="replace", timeout=120,
diff --git a/tests/test_version_picker.py b/tests/test_version_picker.py
index 8d62f90ee..ae97c07fe 100644
--- a/tests/test_version_picker.py
+++ b/tests/test_version_picker.py
@@ -570 +570 @@ def advanced_schema_version(tree, ref=None):
-        path = Path(tree) / name
+        path = Path(tree) / ("src/" + name if (Path(tree) / ("src/" + name)).is_file() else name)
@@ -574,0 +575,3 @@ def advanced_schema_version(tree, ref=None):
+        sys.path.insert(0, str(ROOT / "scripts"))
+        from move_sources import revision_path
+        name = revision_path(tree, ref, name, missing_ok=True)
```

## December 22 candidate procedure

Candidate `2b5ac0b05` merges dev `9018a1481`. The maintainer has approved retaining the published compatibility file at `advanced/compat/codex_compat_advanced.json` and a machine-checked path-only amendment kind. The prior rehearsal below is historical; where it used two copies or left the amendment policy open, these instructions supersede it.

The move now renames the children of `advanced/` except the compatibility directory, which contains exactly one tracked file. Current source, bootstrap and historical releases continue to use that same published path. No second data file is synthesized. The rewrite verifies the selected choice and the complete staged path inventory against the pre-move revision.

### Commands drafted for that release tip

Run from the release checkout in PowerShell after the tool, this report and its tests are committed and the release tag is out. This is the procedure for the maintainer, not a commit performed by this rehearsal.

```powershell
git status --short
$baseline = (git rev-parse HEAD).Trim()
python scripts/move_sources.py --checkout . --compat keep --step move --dry-run
python scripts/move_sources.py --checkout . --compat keep --step move
git diff --cached --stat
git commit -m "Move the source directories and Rust records into their new folders"
python scripts/move_sources.py --checkout . --compat keep --step rewrite --baseline $baseline --dry-run
python scripts/move_sources.py --checkout . --compat keep --step rewrite --baseline $baseline
python scripts/ko_sync.py --reviewed docs/BRAND.md docs/CHANGELOG.md docs/COMPARISON.md docs/CONTRIBUTING.md docs/EDITIONS.md docs/FEATURE_MATRIX.md docs/GUIDE.md docs/ROADMAP.md docs/SECURITY.md docs/STANDARDS.md docs/VERIFY.md
python scripts/move_sources.py --checkout . --compat keep --step proof --baseline $baseline
```

The first status must be clean. The dry move prints each renamed file, then the directory operations and `KEEP advanced/compat/codex_compat_advanced.json (sole tracked copy)`. Inspect the staged renames before the first commit. Dry rewrite prints each file, the generated gate and table, proof totals, and the exact translation review command (use its actual list if the release tip has changed). The real rewrite has the same output and changes working bytes. Inspect the `NEEDS THE MAINTAINER` non-path changes before committing the rewrite; they are not approved by the path-only decision. The proof must report no path-judge problems, while separately reporting unapproved non-path differences. Verify the generated `test_tag_amendments` gate after the maintainer approves any separate substantive decisions. After those decisions are recorded, inspect `git diff --check` and `git diff --stat`, then run the following commands to record the rewrite and generated gate: `git add -A`, `git commit -m "Update source paths and prove the frozen path-only amendments"`. Record the substantive frozen amendments under their separate decision and digest update, referring to the commit that made the edit. Never regenerate old amendment digests merely to silence the gate.

### Amendment proof

`scripts/migration_gate.py` generates the moved `tests/test_tag_amendments.py` rather than editing the original gate here. The ledger gains one `path_only` section containing the full pre-move commit, the compatibility choice, the move table (prefixes and record exceptions), and the exact sorted set of old tag-file names with changed path text. Existing ledger text and digests are preserved. The candidate has 322 amended digests and one dev digest; removing the new `path_only` section from the generated JSON gives exactly the original parsed ledger. The judge maps the actual location back to the tag's path, authenticates the baseline text against the tag or an approved existing digest, regenerates the expected path rewrite, and reverses the rule-produced edits to recover every baseline byte (using the ledger's LF convention). Both directions and the exact list are checked. The old judge receives recovered baseline bytes for accepted entries, and all its original checks remain active. Paths in explicitly historical or installed layouts are protected; ambiguous old/new path locations are rejected. The revision-aware historical readers query source paths in the supplied git tree. The candidate commit resolved `advanced/tests`, `advanced/src/codex_auto_resume_advanced` and `gui/HostApp.cs`; the relocated staged tree resolved all three under `src/`.

### Candidate dry-run and compiled checks

The existing scratch repository already shared the candidate object; local fetch from the worktree was refused by the sandbox, so its own candidate ref was set to the available exact object. Detached scratch checkouts were made at the same revision (unchanged, first relocated, then a final relocated rehearsal). The relocated index has only `advanced/compat/codex_compat_advanced.json` under the old top-level directory. The candidate has 579 files containing `advanced/`, 404 containing `gui/`, and 243 containing `rust/` (`git grep -l -F`, overlapping). The final candidate rewrite changed 1,007 files before generating the gate and ledger (advanced 342, GUI 37, Rust 62, tests 481, build 31, docs 23, core src 20, scripts 2, workflows 6, assets 1, root configuration 2). The frozen proof covered 984 tag files: 535 unchanged, 434 path-only, eight non-path differences (listed below), six absent retired tests and one no-verdict dealing file, with zero path-judge problems. The generated gate planted cases passed for tag and already-amended bytes, an extra byte, changed assertion, omitted/stale path-only list entry, installed path, historical tag path and ambiguous mapping. Both workspaces passed `cargo metadata --locked --offline` and `cargo check --locked --offline --workspace --all-targets`. A direct comparison of every tracked file under both Rust workspaces found zero normalized-byte differences between that compiled tree and the final rewrite before the last historical-reader correction. The latter changes only the Python tool `src/rust/tools/legacy_lines.py`; no Rust source, manifest or build input changed. The four app payload file lists were equal before and after (Python standard 297, advanced 469; Rust standard 48, advanced 72), with no added or removed entry. The file lists were repeated against the final rewrite. This is staging-only, not a release build.

The standard ZIP must exclude `payload/app/advanced/` (including the retained data), `payload/app/src/advanced/`, `payload/app/src/rust/` and `payload/app/src/gui/`, advanced package/skill/binary placements, advanced digests and identifiers. `make_release` selects the core package and entry script explicitly and raises on absent declared application roots; `edition_audit.tracked` requires each requested source root, not merely one of a group; both rebuild audits require removal of the new advanced source root and remove the retained old compatibility directory from their scratch export. `rustscan` raises on an empty crate source inventory; the GUI inventory retains its missing-root failure and historical optional host-list behavior. The Python source and privacy scan changes below preserve their old scopes and prevent missed-file or empty-scan results. These are intended to make the isolation failures loud; full rebuild/artifact byte verification still belongs to the release run.

### Candidate comparison on Python 3.14.7

`python -m unittest discover -s scripts -p test_move_sources.py` passed all eleven tool tests. The final generated gate ran 25 tests: 24 passed, including all five planted cases; the only failure named precisely the eight substantive changes below. The standalone proof returned exit 1 for those eight, with zero path-judge problems. The prior ledger's 322 amended digests and one dev digest were unchanged.

| Paired test part | Candidate before | Relocated result |
| --- | --- | --- |
| `test_tag_amendments`, `test_rust_structure`, `test_layers`, `test_sizes`, `test_names`, `test_ports`, `test_stack`, `test_srcscan` | 131 tests, OK | First pass 136 tests, only the expected `srcscan` amendment gate failure; final gate checked separately. Final structure/path rerun passed (246 tests, one skip). |
| `test_korean`, `test_guiscan`, `test_changelog_credits`, `test_release_titles`, `test_window_modules`, `test_repo_hygiene`, `test_rust_ci_deal` | 142 tests, one pre-existing failure and one local skip | 167 tests including the initial generated gate; named-test hygiene failed when a concurrent fixture was under the scanned build cache, and the two then-unapproved changes failed the gate. Hygiene passed when rerun with isolated temporary directories and the final rules. The final combined structure/path/document/window-source rerun passed 246 tests with one local skip. |
| `test_rust_panic_boundaries`, `test_repeat_coverage`, `test_edition_build`, `test_edition_audit`, `test_released_calls`, advanced compatibility data | Requested modules passed before the move (the advanced compatibility tests also ran in part 5) | 110 tests, one new failure: v0.6.10 still freezes `srcscan.py`. The edition build and audit passed. The four additional released-call scenario shares were stopped before completion; they were not rewritten. |
| Static/pure classes of `test_no_console_windows`, `test_core_ledger`, `test_repeat_check`, `test_plugin`, `test_reproducible`, `test_legacy_bootstraps`, `test_compat_bootstrap*`, `test_compat_surfaces`, `test_rust_release` | 151 tests, one pre-existing failure and one skip | First pass stopped after finding `test_compat_surfaces` and the Rust audit workspace error; compatibility retest passed. The targeted Rust release classes ran nine tests: seven passed, the built-binary budget check skipped (no release binary), and the published-lines check failed. The final published-lines retest passed both tests. |
| `test_catalog_copies`, `test_core_ledger_settings`, `test_core_ledger_watch`, `test_feature_matrix`, `test_installer_rust_files_line`, `test_no_encoded_powershell`, `test_python315_ready`, `test_release_list_bound`, `test_release_notes_hidden_forms`, `test_rust_deep_threads`, `test_rust_windows_languages`, `test_rustdiff_advproxy_retired`, `test_shipped_readme_links`, `test_watcher_sweeps_again`, `test_compat`, selected safe `test_compat_io`, `test_compat_bootstrap*`, `test_legacy_bootstraps` | 202 tests, OK (one skip) | 202 tests, OK (same skip, newest published bootstrap reads this version). |
| Advanced compatibility (including dated data), Rust placement, stack, words, GitHub finding/check/write, measurement shape, package/overlay/skill, remote structure source checks; core host scans, coreproxy, remote-debug static, build tooling, chrome source, pyword scan, Rust release workflow and budget, host shape, Korean word sources, privacy hosts, edition spelling, setup callers, Rust lanes, Rustdiff CI, private-release static | 262 tests, two pre-existing failures and one skip | 262 tests, six failures, one skip. Four new failures were repaired and rerun as described below. |
| Final targeted non-window regression checks, including the new scope rules and workflow assertions | Compared with the preceding parts plus two source-only baseline checks (both OK) | 21 tests, OK. |

The new release-workflow assertion still named bare `rust` in a folder pair, and the Rust lane matrix regex's edition value `advanced\\]` was mistakenly treated as a Windows path. The rustdiff artifact assertion's `/` paths ending in the Python escape `\\n` were also mistakenly converted to backslashes. The final path rules match a consistent separator and require a child in backslash paths; they fix the two workspace pairs and leave the edition value untouched. All three failing workflows passed their targeted reruns. The remote-debug source scan, compatibility payload-membership assertion, and named-test hygiene also passed the targeted reruns. The Rust audit had a bare `STANDARD_WORKSPACE = "rust"` constant, which failed the planted-copy check after relocation; the rule now changes it to `src/rust`. A direct final `Core` inventory probe succeeded with 37,538 literals, and both advanced-only planted-copy tests passed. The Rust release published-lines check exposed an additional historical reader, `rust/tools/legacy_lines.py` (the tagged `gui/*.cs` grep and launcher lookup). The rule now searches both ref-specific GUI pathspecs and tries the old/new launcher inside that ref; the committed `published.txt` was never edited. Both `PublishedLinesTests` passed on rerun, including the byte comparison against the old published tags. The older v0.6.10 gate failure and the eight v0.6.26 non-path entries remain maintainer decisions.

No GUI/csc action or plant classes, real-compiler tests, live product tests, registry writers, network calls, release builds, Rust execution or rustdiff runs were authorized here. Test modules with possible live processes were selected conservatively from import/call closure and then reviewed for safe methods. This is not evidence that every rewritten test module passed; the remaining modules and whole live lanes are left to the maintainer. The comparison deliberately excludes failures already present on the candidate. Skips observed on both layouts were the missing CI branch marker, volume without an 8.3 alternate folder spelling, newest published bootstrap already reading this version, and absent release binaries (cargo check does not build the release executables). The additional pure compatibility characterization, sequence lead and live-view fixture tests passed before and after (18 tests each, one skip). Four further source-only modules (`test_gui_versions_closed`, `test_retry_now_note_review`, `test_update_reopens_on_page`, `test_window_open_findings`) passed before and after (18 tests each). The final rewrite affected 549 `test_*.py` modules; test logs contain at least one case from 62 of those on both layouts. The remaining 487 were not all verified; the conservative scan and manual review excluded possible window/csc, product-start, registry and network cases, and some other modules whose safety or complete call closure was not established.

The three newly created candidate worktrees were removed from the reused scratch repository after the tests ended. The cleanup command for the remaining candidate payload directories, temporary folders and logs was rejected with `Rejected("approval request failed")`; those artifacts remain beneath the Git-ignored `build/cache/car-v0629-move-scratch/.proof/`. The original worktree is still at `2b5ac0b05`, and its only work is this report and the migration scripts.

### NEEDS THE MAINTAINER — substantive frozen changes

Eight files need a separate decision. `tests/guiscan.py` no longer needs one: its optional host-manifest behavior is preserved and its tracked root changes by the path rule.

- `tests/srcscan.py` needs to narrow both tracked and disk enumeration. `src` now contains the advanced implementation, GUI and Rust workspaces. Its root is also used for module-relative names; replacing it with the core package directory would change that contract and omit `src/auto_resume.py`.
- `tests/test_repo_hygiene.py` needs the source scope and qualified-test-name check to retain their former meaning with the nested trees. The migration rules themselves name historical advanced paths; ordinary product and build comments must point to actual files. The rehearsal's concurrent edition-build fixture accidentally appeared in the scan of `build/cache`; subsequent retests use temporary directories beside the scratch checkout.
- `tests/test_compat_surfaces.py` asserted that the first component of every required app path was in `APP_TREES`. The source list must now explicitly identify `src/codex_auto_resume` and the entry script to avoid packing Rust, GUI and advanced sources. Verify membership under a declared path instead, retaining the original coverage of every required file.
- `tests/test_privacy_bare_hosts.py` must include the entry script when a declared app root is a file; otherwise the `tree + "/*"` pattern silently misses it. The bare GUI root also needs a path-only substitution.

- `tests/test_remote_debug_off.py` used to inspect core Python and the advanced package separately. An unrestricted walk of the new `src` also reads Rust tooling and test fixtures, causing the interpreter-argument assertion to fail. Restore exactly the old source coverage.
- `tests/test_release_list_bound.py` likewise scans the two Python packages separately; name the core entry and its package to avoid scanning the advanced tests, Rust tools and advanced Python twice.
- `tests/test_gui_v0623_days.py` reads the core Python sources for the sole `days=True` caller. Restrict this source-only scan to the former scope.
- `tests/test_source.py` reads every old core source file for `latest_turn_id`; after a nested move it would also read Rust binaries, tools and tests. Keep the former core scope.

There is a further gate dependency: `test_released_calls.ReleasedCallsTests.test_the_scenarios_are_the_ones_v0_6_10_was_tested_with` holds `tests/srcscan.py` to v0.6.10 byte identity as a scenario helper. The candidate passes, the relocated tree fails on that helper. The new v0.6.26 amendment kind does not authorize changing that older check. The maintainer must separately authorize the substantive `srcscan.py` change under the v0.6.10 gate before the release; the tool leaves that gate unchanged.

The exact generated diffs follow. These files are deliberately absent from the path-only ledger; the gate rejects them until a substantive decision is recorded.

```diff
diff --git a/tests/srcscan.py b/tests/srcscan.py
index 4e91920f2..386d0b12d 100644
--- a/tests/srcscan.py
+++ b/tests/srcscan.py
@@ -58 +58 @@ def tracked() -> tuple[str, ...]:
-    names = tuple(sorted(name for name in listing.stdout.decode("utf-8").split("\0") if name))
+    names = tuple(sorted(name for name in listing.stdout.decode("utf-8").split("\0") if name and not name.startswith(("src/advanced/", "src/rust/", "src/gui/"))))
@@ -77 +77,2 @@ def on_disk() -> list[Path]:
-    return sorted(path for path in SRC.rglob("*.py") if "__pycache__" not in path.parts)
+    return sorted(path for path in SRC.rglob("*.py") if "__pycache__" not in path.parts
+                  and path.relative_to(SRC).parts[0] not in ("advanced", "rust", "gui"))
diff --git a/tests/test_compat_surfaces.py b/tests/test_compat_surfaces.py
index 308b323f2..1f5785bae 100644
--- a/tests/test_compat_surfaces.py
+++ b/tests/test_compat_surfaces.py
@@ -146 +146 @@ class Fixture(TagFixture):
-            raise AssertionError("not built: car-fake-codex (the Rust lane's release build of rust/)")
+            raise AssertionError("not built: car-fake-codex (the Rust lane's release build of src/rust/)")
@@ -830 +830 @@ class ReleaseTests(unittest.TestCase):
-            self.assertIn(Path(name).parts[0], self.builder.APP_TREES)
+            self.assertTrue(any(Path(name).is_relative_to(tree) for tree in self.builder.APP_TREES), name)
diff --git a/tests/test_gui_v0623_days.py b/tests/test_gui_v0623_days.py
index fb420a1e6..7b95fc62d 100644
--- a/tests/test_gui_v0623_days.py
+++ b/tests/test_gui_v0623_days.py
@@ -202 +202 @@ class TrayGateTests(unittest.TestCase):
-        callers = [path for path in (ROOT / "src").rglob("*.py") if "days=True" in path.read_text(encoding="utf-8")]
+        callers = [path for path in [ROOT / "src" / "auto_resume.py", *(ROOT / "src" / "codex_auto_resume").rglob("*.py")] if "days=True" in path.read_text(encoding="utf-8")]
diff --git a/tests/test_privacy_bare_hosts.py b/tests/test_privacy_bare_hosts.py
index c2a44b2a2..97119f877 100644
--- a/tests/test_privacy_bare_hosts.py
+++ b/tests/test_privacy_bare_hosts.py
@@ -13 +13 @@ build/plugin-mcp.json - and the launcher's build/install/), every file of script
-into what ships: the window's (gui/, advanced/gui/) and the setup program's (build/setup/). The URL test and the
+into what ships: the window's (src/gui/, src/advanced/gui/) and the setup program's (build/setup/). The URL test and the
@@ -104 +104 @@ NO_HOST_ADDRESSES = frozenset(("127.0.0.1", "0.0.0.0"))
-NOT_ADDRESSES = {"1.0.0.0": ("build/setup/setup.manifest", "gui/app.manifest", "gui/host.manifest"), "4.0.0.0": ("gui/SoftCombo.cs",),
+NOT_ADDRESSES = {"1.0.0.0": ("build/setup/setup.manifest", "src/gui/app.manifest", "src/gui/host.manifest"), "4.0.0.0": ("src/gui/SoftCombo.cs",),
@@ -107 +107 @@ NOT_ADDRESSES = {"1.0.0.0": ("build/setup/setup.manifest", "gui/app.manifest", "
-                 "192.168.0.2": ("advanced/gui/AdvancedExamples.cs",)}
+                 "192.168.0.2": ("src/advanced/gui/AdvancedExamples.cs",)}
@@ -111 +111 @@ COURIER_ONLY = re.compile(r"^(?:api\.telegram\.org|status\.openai\.com)$")
-ADVANCED = "advanced/src/"
+ADVANCED = "src/advanced/src/"
@@ -114 +114 @@ ADVANCED = "advanced/src/"
-COMPILED_OR_READ = ("scripts", "build/install", "gui", "advanced/gui", "build/setup", "advanced/src", "advanced/skills")
+COMPILED_OR_READ = ("scripts", "build/install", "src/gui", "src/advanced/gui", "build/setup", "src/advanced/src", "src/advanced/skills")
@@ -124 +124 @@ def shipped_files() -> list:
-            patterns.append(tree + "/*")
+            patterns.append(tree if tree in make_release.APP_FILES else tree + "/*")
@@ -141 +141 @@ def catalog_keys() -> frozenset:
-    for catalog in ("src/codex_auto_resume/locales/en.json", "advanced/src/codex_auto_resume_advanced/locales/en.json"):
+    for catalog in ("src/codex_auto_resume/locales/en.json", "src/advanced/src/codex_auto_resume_advanced/locales/en.json"):
@@ -237 +237 @@ class BareHostTests(unittest.TestCase):
-        for wanted in ("gui/SoftTheme.cs", "advanced/gui/AdvancedPage.cs", ".codex-plugin/plugin.json",
+        for wanted in ("src/gui/SoftTheme.cs", "src/advanced/gui/AdvancedPage.cs", ".codex-plugin/plugin.json",
@@ -242,2 +242,2 @@ class BareHostTests(unittest.TestCase):
-        self.assertTrue(any(name.startswith("advanced/skills/") for name in read))
-        self.assertTrue(any(name.startswith("advanced/src/") for name in read))
+        self.assertTrue(any(name.startswith("src/advanced/skills/") for name in read))
+        self.assertTrue(any(name.startswith("src/advanced/src/") for name in read))
diff --git a/tests/test_release_list_bound.py b/tests/test_release_list_bound.py
index d67c233fc..578b9b574 100644
--- a/tests/test_release_list_bound.py
+++ b/tests/test_release_list_bound.py
@@ -37,2 +37,2 @@ class BoundTests(unittest.TestCase):
-        readers = [*sorted((ROOT / "gui").glob("*.cs")), *sorted((ROOT / "advanced" / "gui").glob("*.cs")),
-                   *sorted((ROOT / "src").rglob("*.py")), *sorted((ROOT / "advanced" / "src").rglob("*.py"))]
+        readers = [*sorted((ROOT / "src" / "gui").glob("*.cs")), *sorted((ROOT / "src" / "advanced" / "gui").glob("*.cs")),
+                   ROOT / "src" / "auto_resume.py", *sorted((ROOT / "src" / "codex_auto_resume").rglob("*.py")), *sorted((ROOT / "src" / "advanced" / "src").rglob("*.py"))]
diff --git a/tests/test_remote_debug_off.py b/tests/test_remote_debug_off.py
index 6b588d260..da2dc7701 100644
--- a/tests/test_remote_debug_off.py
+++ b/tests/test_remote_debug_off.py
@@ -46,3 +46,3 @@ WRONG = "disable_remote_debug"
-PRODUCT_PY = (sorted((ROOT / "src").rglob("*.py")) + [ROOT / "scripts" / "plugin_setup.py",
-              ROOT / "scripts" / "watcher_launcher.py"] + sorted((ROOT / "advanced" / "src").rglob("*.py")))
-WINDOW_CS = sorted((ROOT / "gui").glob("*.cs")) + sorted((ROOT / "advanced" / "gui").glob("*.cs")) + \
+PRODUCT_PY = ([ROOT / "src" / "auto_resume.py"] + sorted((ROOT / "src" / "codex_auto_resume").rglob("*.py")) + [ROOT / "scripts" / "plugin_setup.py",
+              ROOT / "scripts" / "watcher_launcher.py"] + sorted((ROOT / "src" / "advanced" / "src").rglob("*.py")))
+WINDOW_CS = sorted((ROOT / "src" / "gui").glob("*.cs")) + sorted((ROOT / "src" / "advanced" / "gui").glob("*.cs")) + \
@@ -98 +98 @@ class StaticTests(unittest.TestCase):
-                         "advanced/src/codex_auto_resume_advanced/codex/wmi_escape.py"):
+                         "src/advanced/src/codex_auto_resume_advanced/codex/wmi_escape.py"):
@@ -128 +128 @@ class StaticTests(unittest.TestCase):
-        """v0.6.27 (P6 S6.2a): every start of the window's is the installation's core (gui/CoreExe.cs), and the MCP and
+        """v0.6.27 (P6 S6.2a): every start of the window's is the installation's core (src/gui/CoreExe.cs), and the MCP and
@@ -143,2 +143,2 @@ class StaticTests(unittest.TestCase):
-        self.assertFalse((ROOT / "gui" / "McpLauncher.cs").exists())
-        self.assertFalse((ROOT / "gui" / "HookLauncher.cs").exists())
+        self.assertFalse((ROOT / "src" / "gui" / "McpLauncher.cs").exists())
+        self.assertFalse((ROOT / "src" / "gui" / "HookLauncher.cs").exists())
diff --git a/tests/test_repo_hygiene.py b/tests/test_repo_hygiene.py
index 954809646..fcff069be 100644
--- a/tests/test_repo_hygiene.py
+++ b/tests/test_repo_hygiene.py
@@ -48 +48 @@ SYNTHETIC_UUID = re.compile(
-# view goes through (gui/HostApp.cs, v0.6.17); and the power plan's sleep subgroup and Allow wake timers setting, as
+# view goes through (src/gui/HostApp.cs, v0.6.17); and the power plan's sleep subgroup and Allow wake timers setting, as
@@ -51,3 +51,3 @@ SYNTHETIC_UUID = re.compile(
-GUID_ALLOWLIST = {"gui/app.manifest",
-                  "gui/host.manifest",              # the watcher host's compatibility ids (v0.6.27)
-                  "gui/HostApp.cs",
+GUID_ALLOWLIST = {"src/gui/app.manifest",
+                  "src/gui/host.manifest",              # the watcher host's compatibility ids (v0.6.27)
+                  "src/gui/HostApp.cs",
@@ -58 +58 @@ GUID_ALLOWLIST = {"gui/app.manifest",
-                  "advanced/src/codex_auto_resume_advanced/measure.py",
+                  "src/advanced/src/codex_auto_resume_advanced/measure.py",
@@ -61 +61 @@ GUID_ALLOWLIST = {"gui/app.manifest",
-                  "advanced/src/codex_auto_resume_advanced/win/waketimer.py"}
+                  "src/advanced/src/codex_auto_resume_advanced/win/waketimer.py"}
@@ -154,2 +154,3 @@ class NamedTestFileTests(unittest.TestCase):
-    NAMED = re.compile(r"(?<![\w/.])((?:advanced/)?tests/[\w/]+\.py)")
-    SOURCES = ("src", "gui", "advanced/src", "advanced/gui", "scripts", "build")
+    NAMED = re.compile(r"(?<![\w/.])((?:(?:src/)?advanced/)?tests/[\w/]+\.py)")
+    SOURCES = ("src/codex_auto_resume", "src/auto_resume.py", "src/gui",
+               "src/advanced/src", "src/advanced/gui", "scripts", "build")
@@ -161 +162,2 @@ class NamedTestFileTests(unittest.TestCase):
-            for path in sorted((ROOT / base).rglob("*")):
+            source = ROOT / base
+            for path in ([source] if source.is_file() else sorted(source.rglob("*"))):
@@ -167 +169,4 @@ class NamedTestFileTests(unittest.TestCase):
-                    if not ((ROOT / name).is_file() or (ROOT / "advanced" / name).is_file()):
+                    if (path.relative_to(ROOT).as_posix() in ("scripts/move_sources.py", "scripts/migration_gate.py")
+                            and name.startswith("advanced/")):
+                        name = "src/" + name  # migration rules name the historical location
+                    if not ((ROOT / name).is_file() or (ROOT / "src" / "advanced" / name).is_file()):
diff --git a/tests/test_source.py b/tests/test_source.py
index 63298e96e..7a50f8f14 100644
--- a/tests/test_source.py
+++ b/tests/test_source.py
@@ -1032 +1032 @@ class StaticQueryTests(unittest.TestCase):
-        for path in (ROOT / "src").rglob("*"):
+        for path in [ROOT / "src" / "auto_resume.py", *(ROOT / "src" / "codex_auto_resume").rglob("*")]:
```

The candidate has `tests/repeatcheck/*`, `tests/test_repeat_*.py`, `advanced/tests/RepeatAdvanced.cs` and `test_repeat_advanced.py`; their source references are rewritten, including paired bare GUI paths. `git ls-files` found neither `tests/rustdiff/tick_time.py` nor `build/repeat*` at 2b5ac0b05. These cannot be rehearsed at this revision; the rule-based rewrite will inspect files present on the release tip.

### Outside this checkout

The actual private `codex-compat-admin` repository and the maintainer's measurement-session scripts are not available under this worktree. Visible references are the `recorded_by` fields in `docs/evidence/compat/codex-cli-*.json` (line 6), `scripts/bootstrap.ps1` line 247, `advanced/src/codex_auto_resume_advanced/compatdata.py` lines 8 and 57, `advanced/rust/crates/car-adv/src/compatdata.rs` line 40, and the measurement commands and evidence locations recorded in `docs/FEATURE_MATRIX.md` lines 203 and 687–688 and `rust/MQR-RUNBOOK.md`. Keep the published compatibility path in the private publisher. Inspect its local checkout/repository-source paths and the measurement scripts for the old `advanced/`, `rust/` and `gui/` roots; change source references to their `src/` locations and Rust records to `docs/rust/`. Their private filenames and line numbers cannot be determined from this checkout. Only the maintainer can run the GUI modules and release builds, full Rust execution and rustdiff proofs, verify release executable bytes, and publish or update the private tools.

## Archived prior rehearsal (superseded decisions)

Baseline `4f16024877e1d8ec785b671fe1ae24793bcae20f`, branch `car-v0629-move`. This is a maintainer's working record for the folder move in PLAN-v0.6.28.md §1.5, deferred until after the v0.6.28 release.

## Running the tool

Run `python scripts/move_sources.py --checkout <release-checkout> --compat <keep|move> --step move --dry-run` first. The move step uses Git renames, including `rust/*.md` to `docs/rust/`. In the keep variant it copies the advanced compatibility baseline back to the old path and stages the copy. Record the move in its own commit. Then run `--step rewrite --dry-run`, inspect the per-file inventory and run `--step rewrite`. The tool computes the rewrite before changing any contents. Use `--step proof --baseline <pre-move-commit>` to compare the frozen test bytes with the authorized baseline. The compatibility choice is mandatory at every step.

The rules recognize repository-relative strings, path joins, Windows separators, relative references resolved through the tracked source inventory, workflow directory fields, parent indexes selecting the repository root and source manifests. Semantic edits have explicit anchors, so a changed release tip requires review. The frozen test proof independently permits only rule-generated path edits, reverses those edits with offsets derived from authenticated baseline bytes, and rejects any other change. The tag's amendment ledger is read from the baseline revision. The proof does not grant an amendment or replace the project's gate.

## Scope and obstacles

| Plan item | Evidence and handling |
| --- | --- |
| 1. Installed paths | Both compatibility URLs are present in released bootstrap source. See below. |
| 2. Frozen tests | The tag and amendment bytes remain authoritative. The new proof is separate from `tests/test_tag_amendments.py` and the ledger. |
| 3. Path users | The checkout has 576 files containing `advanced/`, 401 containing `gui/`, and 240 containing `rust/` (`git grep -l -F`, overlapping counts). These are broader than live repository path references. |
| 4. Packaging and scans | The Python archive currently walks all of `src`. The Rust archive already selects `src/codex_auto_resume`. The migration narrows the Python app source and keeps the advanced package and skill's installed destinations. Source scans and the rebuild audit require independent attention. |
| 5. Relative Rust references | Both workspaces move down one level, so their dependencies on each other often keep the same relative spelling. Crossings to unmoved files need another parent level. |
| 6. External tooling and workflows | Six workflow files were listed in the plan. The private compatibility administration repository and measurement tools are outside this checkout. Their changes must happen with the release, after the compatibility decision. |
| 7. Other worktrees | Existing worktrees and tags keep their original paths. Git rename detection helps later integrations, but historical path readers must select the layout of the revision being read. |

On this tip, `git grep -n -F 'ROOT /'` followed by the literal `ROOT / "gui"`, `ROOT / "advanced"` or `ROOT / "rust"` under the two test directories counts 189, 186 and 116 lines respectively. Broader path joins that mention those directory names later in the expression count 250, 188 and 160. There are 163 Rust/TOML lines mentioning `../` in `include!`, `include_str!`, `include_bytes!`, `#[path]` or a manifest `path =` entry. Thirty Markdown files contain the slash path spellings. Relative Rust joins through `CARGO_MANIFEST_DIR` must be resolved from the crate manifest, whereas include paths are relative to the source containing them. Computed walks with multiple `parent()` calls, arguments pointing into extracted historical trees, and relative strings with a different runtime base still require review.

The English and Korean CONTRIBUTING documents each contain two absolute GitHub `blob/main/rust/GROUNDWORK.md` URLs, separate from the Markdown link label. The branch-link rule updates all four to `blob/main/docs/rust/GROUNDWORK.md`, while preserving URLs that point at historical tags.

Both `tools/rustflags.sh` files discover the shared folder by walking up from the workspace until `rust/crates/car-host/Cargo.toml` is found. The same local expression finds `src` after relocation, one level above the standard workspace and two above the advanced workspace. This preserves the existing relative crate spellings used by the path remap and the distinction that activates the advanced metadata wrapper. Verify the `/repo` remap and `CAR_METASEED_ROOT` behavior with the real rebuild byte comparison before release.

## Installed compatibility contracts

`git grep -n -F 'main/advanced/compat/codex_compat_advanced.json' v0.6.20-beta.4 v0.6.27 v0.6.28-beta.2 -- scripts/bootstrap.ps1` returns the URL at lines 232, 237 and 247 respectively. `git grep -n -F 'main/src/codex_auto_resume/data/codex_compat.json' v0.6.5 v0.6.27 v0.6.28-beta.2 -- scripts/bootstrap.ps1` returns lines 120, 228 and 238. `git grep -n REPOSITORY_PATH v0.6.27 -- advanced/src advanced/rust` also finds the advanced repository path in `compatdata.py` and `compatdata.rs`.

Across the 72 local `v0.6.*` tags, `git grep -l -F` restricted to the actual `/main/…` URL strings in `scripts/bootstrap.ps1` finds the standard compatibility URL in 67 tags and the advanced URL in 29. The two v0.6.28 betas account for the increase over the plan. The standard path stays where it is. The new consumers use the new advanced path in either variant. If the advanced compatibility choice is keep, the publisher must keep both copies synchronized for existing installations. The scratch keep copy and canonical file had identical SHA-256 digests. If it is move, previous advanced versions cannot refresh from the old URL. The plan records their fallback to locally held data. That runtime fallback has not been exercised here. `scripts/bootstrap.ps1` remains in place as required by existing consumers (`v0.6.27:gui/DashboardMaintenance.cs`, line 274 combines the installation root with `app`, `scripts`, `bootstrap.ps1`).

## Archive and scan boundaries

The standard ZIP must contain no `payload/app/src/advanced/`, `payload/app/src/gui/` or `payload/app/src/rust/`, and no byte-for-byte advanced files, identifiers, advanced skills, advanced binaries or advanced package. The advanced archive still installs its package under `payload/app/src/codex_auto_resume_advanced/` and its skill under `payload/app/skills/`. The release's Rust data-only app collection already names the core package specifically. The Python app collection must keep `src/auto_resume.py` and `src/codex_auto_resume/` without including the newly nested trees.

In `tests/srcscan.py`, both the tracked list and disk walk would absorb Rust tooling and the advanced Python package under `src`. The migration restricts them to the former scope. `tests/guiscan.py` must list the new GUI root and reject a missing host manifest. `build/edition_audit.py` and `build/rust_edition_audit.py` remove the advanced source tree during the independent standard rebuild. The previous `ignore_errors=True` followed by an existence check would silently accept the old path; the migration makes missing removal fail. In the keep variant the compatibility copy is a repository data file, outside the standard archive.

Review the `advanced/rust/tools/check_rebuild.sh` archive arguments and the directory existence checks together. A profile scan with no binaries and an inventory scanning no requested files cannot establish edition isolation. `build/edition_audit.py:tracked` already fails on an entirely empty list, but mixed tree arguments can hide a missing individual tree. The same applies to any `glob` or `rglob` used for rules about absence. The release job's real reproducibility and binary digest checks remain to be run on the final release tip.

## Rehearsal results

The outer scratch location was denied by the sandbox. A normal local `git clone --shared --no-hardlinks` also failed. The fallback repository was initialized inside `.scratch-move`, with its own index, refs for the release tags, and an alternate pointing to the original Git object store. `git archive HEAD` populated the exact baseline tree. The `move` variant uses a detached checkout of that scratch repository. Neither operation changes the original repository's refs or index.

An initial keep rehearsal ran all eight renames plus the compatibility copy, and rewrote 994 files. The file count by original top-level area was advanced 339, gui 37, rust 55, tests 478, build 31, docs 23, src 20, scripts 2, workflows 6, assets 1 and two root configuration files. Six workflows were changed (`python-lanes.yml`, `release.yml`, `rust.yml`, `rustdiff.yml`, `sync-ko.yml`, `test.yml`). The three C# compile lists move with their folders and their repository-relative source entries are rewritten. No compiler or GUI is run by the tool.

The keep app payload comparison used `make_release.collect_app`, `make_release.collect_advanced` and `rust_release.collect_app` directly, with empty staging directories. These functions copy data and rewrite the staged README; they do not build or launch the product. Every list was identical before and after.

| Payload collector | Standard files | Advanced files | Added or removed |
| --- | ---: | ---: | --- |
| Python | 297 | 469 | None |
| Rust | 48 | 72 | None |

The Rust-shaped app payload bytes differed in three files in each edition (`docs/CONTRIBUTING.md`, `docs/SECURITY.md`, `scripts/bootstrap.ps1`). They reflect source path references in the text, including bootstrap comments pointing to the C# setup and dashboard. In the Python app payload 23 standard and 45 advanced files differ, including the same three files. Most are comments and docstrings that point to the source or a test. The changed core Python modules are `addremove`, `brand` (`__init__`, `scale`, `shape`), `checkup`, `commands/base`, `commands/status`, `l10n`, `rescan`, `settings`, `ui/popup` (`menuplan`, `model`, `motion`, `theme`), `ui/tray` (`dashboard`, `menu`), and `win` (`handover`, `kernel`, `textsize`, `typeface`). The additional advanced modules are `__init__`, `autocheck`, `codex` (`goals`, `threads`, `turns`, `wmi_escape`), `compatdata`, `control` (`earlycheck`, `hookplugin`), `engine/updatecheck`, `evidence`, `hook/handler`, `measured`, `plug`, `policy`, `report/records`, `standards`, `state/analytics`, `statement`, `surfaces`, `vocabulary`, `watchlog`. This is a byte comparison of the app payload only. Complete ZIP/Setup executable bytes and compiled code behavior remain unverified.

The first frozen proof covered 440 candidate files across the tag's 984 frozen files, including helpers and data. 432 passed (244 tag, 187 approved amendments, one approved dev text). Eight failed. There are 854 `test_*.py` modules among the tag's 984 files, which explains the plan's scope count. The final proof also looks at the baseline's text, since an existing approved amendment may introduce a new path reference.

| Initial proof failure | Reason |
| --- | --- |
| `advanced/tests/test_advanced_python_card_reads.py` | Retired and absent at the release baseline. |
| `advanced/tests/test_advanced_python_choice.py` | Same. |
| `advanced/tests/test_advanced_python_deadlines.py` | Same. |
| `advanced/tests/test_advanced_python_retire.py` | Same. |
| `advanced/tests/test_advanced_python_sweep_later.py` | Same. |
| `advanced/tests/test_advanced_python_trickle.py` | Same. |
| `tests/data/durations.json` | The ledger classifies this as `no_verdict`, with no approved digest. |
| `tests/guiscan.py` | Missing-manifest and git listing checks need substantive review in addition to path substitutions. |

The proof verifies the exact permitted text transformation. It cannot establish that a string referring to a fixture, historical tree or installed layout should have changed. These contexts need reviewer attention. For example, the released registry's `on_an_installation` uses a parent index relative to the installed `app/src` package and must keep that index. The evidence module's `DEFAULT_DIRECTORY` uses a repository-root index and needs to move. The first rehearsal showed that the parent count rule was off by one; the tool now distinguishes the root index, with an explicit installed registry exception and a unit test.

Historical readers found with `git grep` include `tests/rustdiff/advledger_s72a.py`, `advledger_s72d.py`, `advledger_s72e1.py`, `advledger_s72e2.py` and `diffs_stdfix_launcher.py`. Those read old `advanced/tests`, `advanced/src` and `gui` paths through `git archive`, `git ls-tree` or `git show` on a tag. `diffs_leaves_brand.py` reads `HEAD:gui/Brand.cs`, which instead needs the new path. These cases require the revision-aware review before any rustdiff run. The migration must keep the old side of any such comparison in its original layout.

The tool prints `REVIEW` and leaves the five identified reference readers and `tests/test_tag_amendments.py` untouched, so a broad path substitution cannot change a historical lookup into a nonexistent one. The tag reader's amendment policy and the revision-aware readers are deliberately left for the maintainer's decision and follow-up work.

In the subsequent move rehearsal the proof's broader candidate selection includes the baseline's path literals and the actual modified files. Among the 854 tag test modules, it checked 475 candidates, 469 passed (252 tag, 216 approved amendments, one approved dev text), and six were the retired, absent Python tests in the table. The count of source files with slash or quoted directory literals in the 848 surviving modules is 469 on both the plan commit and this tip. The plan's 463 path count could not be reproduced with that textual query. The 475 includes the six absent tag modules. Across all frozen files the proof checked 493 candidates, 484 passed, and nine failed. The additional failure is `tests/srcscan.py`, whose source-scan exclusion is a semantic edit outside the proposed path-only amendment. The ledger's no-verdict durations file is the third non-module exception.

Both compatibility variants completed `cargo metadata --locked --offline --format-version 1` from each moved workspace (four exit codes 0). Both variants had identical app payload file lists in the Python and Rust collectors (counts above). The first keep rehearsal ran the following structure and path modules on Python 3.13:

`test_layers test_sizes test_names test_ports test_stack test_rust_structure test_korean test_changelog_credits test_release_titles test_guiscan test_window_modules test_srcscan test_repo_hygiene test_rust_ci_deal`

253 tests ran in 863.140 seconds, 247 passed, five skipped and one failed. The only failure was `test_korean.MappingTests.test_no_translation_is_stale`. Eleven paired documents have new path text and await updating their review digests. The exact command after reviewing both languages is

```text
python scripts/ko_sync.py --reviewed docs/BRAND.md docs/CHANGELOG.md docs/COMPARISON.md docs/CONTRIBUTING.md docs/EDITIONS.md docs/FEATURE_MATRIX.md docs/GUIDE.md docs/ROADMAP.md docs/SECURITY.md docs/STANDARDS.md docs/VERIFY.md
```

Four important skips are `test_window_modules.ListTests` on Python 3.13, since the release's configured interpreter is 3.14. The local branch-language test also skips where CI has not supplied a branch. The Rust structure tests passed and reported four long-file pin decreases in the existing tree (`engine/usagestop.rs`, `transport/mod.rs`, `control/host.rs`, `platform/spawn.rs`). These are warnings, not failures.

The first rewrite missed the root wildcard `rust/**` in `.gitattributes`, which made Git warn that LF would become CRLF. The tool now handles root wildcards and preserves LF for `src/rust/**`, `src/advanced/rust/**` and the five moved records under `docs/rust/**`. The `rust/target/` and advanced target rules in `.gitignore` move with their workspaces. This matters for the script and golden-file bytes on a fresh checkout.

The later rewrites completed in both variants with 997 files changed before the final source-tree discovery adjustments. The 15 neutral scenario modules named in `tests/neutral.py` were absent from the rewrite list, so the separate v0.6.10 scenario freeze is undisturbed. The second proof in both variants returned the same 475 test-module candidates and 469 successful inversions listed above. The scratch reruns restored the move index before rewriting, temporarily using the old attributes; Git then correctly warned that the resulting CRLF would become LF under the new attributes. The tool preserves the existing working file's bytes apart from its actual substitutions.

The source-tree discovery review exposed nine additional Rust files requiring rules beyond slash substitutions. `car-adv/src/product/mod.rs` derives the repository from the executable's `target` ancestor and looks for the edition package, `product/source_tree_tests.rs` plants that structure, and `car-adv-bin/examples/car-core-stub.rs` uses a project-root environment variable. `car-harness/src/ratchet.rs` locates the standard workspace from the repository root and `car-harness/tests/ratchet.rs` plants its path. Four car-bin tests use `CARGO_MANIFEST_DIR.ancestors().nth(3)` to reach the repository (`bridge_set_aside.rs`, `outside_seams.rs`, `twin_edition_from.rs`, `twin_machine/mod.rs`). The final rules account for the additional source level while preserving the installed archive-root logic and the relative path between the two workspaces. They were applied to the scratch keep tree by recomputing the final rule output from the baseline. The Rust program behavior still needs compiled tests after the maintainer authorizes the actual relocation. Neither Cargo metadata nor the Python static scans compile those functions.

The same review caught the parent computations in `advanced/tests/test_advanced_report_github.py` and `test_advanced_measure_mqo.py`. They now resolve the core source at the new repository depth. Both rebuild audits also remove the optional retained compatibility folder from the exported tree, after requiring the actual new advanced source directory to be removed. The late rule adjustments affect 15 files, six of which were new to the previous 997-file rewrite inventory, bringing the observed final keep rewrite to 1,003 files. `car-bin/tests/mcp_launcher_image.rs` uses `concat!` to obtain a path relative to `CARGO_MANIFEST_DIR`; the compiler probe must ascend four levels to the manifest instead of three. The evidence module's default measurement directory selects the deeper parent only in the new source layout, preserving the existing default for the installed Python package. The final keep proof checks 476 tag test-module candidates, with 470 successful inversions (253 tag, 216 amended, one dev) and six absent retired modules. Across helpers and data it checks 494, with 485 successful inversions and the same nine non-passing entries enumerated above. The two computed-path test fixes introduce no additional proof failure.

The move rehearsal repeated the 14-module Python static suite on the actual release interpreter, Python 3.14.7. After the scratch-only `ko_sync.py --reviewed` command for the eleven bilingual documents, all 253 tests ran in 1,445.940 seconds, with 252 passing and one local-CI-branch skip. In particular the four `test_window_modules.ListTests` checks skipped in the first run passed. The last Rust source-discovery, measurement-root and absolute-link rules were identified during that run, so the 253-test result predates their application. After applying them to both scratch checkouts, both final proofs returned the same 470/476 test-module and 485/494 file results. The four corrected absolute URLs were counted in each checkout, and `test_korean.MappingTests` (eight tests) passed after refreshing CONTRIBUTING's scratch review digest. The final script's own nine tests (`python -m unittest discover -s scripts -p test_move_sources.py`) passed, including the inverse proof, current-branch versus historical links, relative Rust joins and parent depth.

## Pending at the release tip

- Choose `--compat keep` or `--compat move`, and authorize the frozen test path-only amendment policy. The migration tool never updates `tests/tag_amendments.json`. Both substantive frozen scan changes (`tests/guiscan.py`, `tests/srcscan.py`) need review besides that path-only policy.
- Review the six `REVIEW` entries and other revision-dependent or computed path uses. Update the private compatibility administrator and measurement tools, including synchronizing both compatibility data copies if kept.
- Review both languages' path patch and run the printed `ko_sync.py --reviewed` command. Run the complete release layout, Rust build, GUI and rustdiff gates at the release tip, then perform the four-artifact file-list and byte comparison. This rehearsal did not run a release build, GUI, real installation or complete suite.
- Scratch cleanup was blocked by the execution backend with `Rejected("approval request failed")`, both for the recursive removal and the narrower file-by-file attempt. The scratch repository was moved into the Git-ignored `build/cache/car-v0629-move-scratch/` to prevent it being committed by the caller. The original scratch location is absent. Remove the retained cache with `Remove-Item -LiteralPath 'build/cache/car-v0629-move-scratch' -Recurse -Force` when the execution approval service permits it. No test process remains running.
