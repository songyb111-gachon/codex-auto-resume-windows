# Seat pyword: every word the Rust build shows or prints that names Python

The maintainer, 2026-12-05: "설치 프로그램 로그 같은거도 다 수정했어? 파이썬 빠지고 러스트로 바뀐거에 맞추어서", and later the
same day "apng 설치 장면에 파이썬 언급이 있길래". From v0.6.27 no Python ships: the programs are the Rust core
(`app\bin\codex-auto-resume.exe`, `car_core.dll`), the C# watcher host `CodexAutoResume.exe` and Settings
(`CodexAutoResumeSettings.exe`), the setup, link and MCP launchers; `runtime\python.exe` and `pythonw.exe` are car-legacy's
stand-ins that accept only the command lines earlier versions published.

Searched: Python, python.exe, pythonw.exe, interpreter, .py/.pyw/.pyc, pip, bytecode/`__pycache__`, PEP numbers, Python
versions, "bundled runtime" - in every catalog value (standard `src/codex_auto_resume/locales`, its Rust copy
`src/rust/crates/car-words/locales`, the advanced `src/advanced/src/codex_auto_resume_advanced/locales`, which the Rust advanced
build reads from disk; all 22 languages), every string literal outside test code of the shipped Rust crates
(`src/rust/crates`, `src/advanced/rust/crates`; car-harness ships in no archive), the shipped C# (`src/gui/`, `src/advanced/gui/`,
`src/setup/window/`), what `src/setup/rust/install.ps1` and `scripts/bootstrap.ps1` print, the exported diagnostics report,
the MCP tools' descriptions (`car-control mcp/tools.rs`), car-legacy's refusal, and the install motion's scripted run
(`scripts/build/motion`). The user documents were seats docsa/docsb's and are not re-audited here; nothing the product says
contradicts them.

Classes: **A** true as it stands (or a file name / key a program reads, kept byte for byte); **B** unreachable in the Rust
build; **C** reachable and untrue - fixed. A Rust literal without a space (a path, a key, an enum word) is a name a program
reads, not a sentence; those are listed once per file, not per occurrence.

## Fixed (C)

| # | file:line | text (before) | why untrue | fix | sha |
|---|---|---|---|---|---|
| C1 | src/setup/rust/install.ps1:2716 | `Ok 'Bundled Python is not needed any more: runtime\ keeps only the two stand-ins earlier versions start'` | printed on every install and update; a first installation never had a bundled Python, and the maintainer wants the log to name none | `Ok 'The program files are in place'` | b3797d0ca |
| C2 | src/gui/InstallerFlow.cs:775, :800 (Installing 0.60, Updating 0.65) | milestones `"[ok] Bundled Python"` only | the setup window's bar would not move on C1's new line | a second milestone `"[ok] The program files are in place"` at the same place and step ("plugin"); the old one stays for an earlier version's own installer (Install another version...) | b3797d0ca |
| C3 | scripts/build/motion/install-scenes.json:68 | `  [ok] Bundled Python ${python} (no system Python needed)` | the README's install animation showed a Python the Rust installer does not print | `  [ok] The program files are in place` | 0f3bc1a35 |
| C4 | scripts/build/motion/install-scenes.json:16-65 | `progress: files N/333` | 333 was the Python payload's count; the standard Rust payload has 56 files (scripts/build/rust_release.py's collect_app 48 + app\bin 5 + app\mcp 1 + runtime 2) | the same 50 lines counting to 56 (`round(56*k/50)`), holds unchanged | 0f3bc1a35 |
| C5 | scripts/build/motion/update-preview-scenes.json:56, :44-52 | the Bundled Python line; `files 100/200/333 of 333` | as C3 and C4 | the program files line; `19/37/56 of 56` | 0f3bc1a35 |
| C6 | scripts/build/motion/install-en.json:11, install-ko.json:11, update-preview-ko.json:13 | `"python": "3.14"` | the value fed only C3's line | dropped | 0f3bc1a35 |
| C7 | advanced locales, `statement.crash_restart.departs` (22 languages) | "...a second pythonw.exe of its own, the launcher kept beside the watcher, is not on it..." | the Rust launcher starts the host's own image as the supervised watcher (car-watcher api.rs `child_program`) | `pythonw.exe` -> `CodexAutoResume.exe`, each language's value line alone; meaning unchanged, so no revision bump | e467bf8a9 |
| C8 | advanced locales, `statement.local_api_lan.stop` (22 languages) | "...the rule Windows made for this product's pythonw.exe stays..." | the status server listens in the courier, `app\bin\codex-auto-resume.exe` (car-adv courier/launch.rs `program`, courier/api.rs) | `pythonw.exe` -> `codex-auto-resume.exe`; no revision bump | e467bf8a9 |
| C9 | src/rust/crates/car-watcher/src/launcher.rs:336 (launcher.log) | "no pythonw.exe to run a supervised watcher under; running it here" | the Rust launcher's child is the host's image, not an interpreter | "no watcher program to start a supervised watcher with; running it here" | 77b85bb2b |
| C10 | src/rust/crates/car-watcher/src/launcher.rs:458 (launcher.log) | "the state is newer than this engine, and there is no pythonw.exe to start the installed copy under; not starting again" | as C9 | "... there is no watcher program to start the installed copy with; not starting again" | 77b85bb2b |
| C11 | src/rust/crates/car-bin/src/cli.rs:1259 (`doctor`, `status`) | "autostart : registered, but its interpreter is missing" / "its launcher is missing" | for a Rust sign-in value (`CodexAutoResume.exe --home <home> run`) the first word is the host program and the second the home folder | `autostart_missing`: for a value whose program is `CodexAutoResume.exe`, "its program" / "its home folder"; any other value (a Python version's) keeps the reference's words | 77b85bb2b |
| C12 | car-words' copies of the standard catalogs, `msg.not_installed_hint` (22 languages; shown by car-bin setup.rs `cmd_setup` on a home with no installation) | "Nothing else is needed first: no Python, no administrator rights and no manual download." (A1: true of the Rust build, kept as it stood) | not untrue, but a leftover of the Python era; the maintainer, 2026-12-06 ("drop 'no Python' from the in-app not-installed hint in the 22 languages too, in beta.2?" - "응") | each language's sentence without its Python clause and with the list joiner mended ("Nothing else is needed first: no administrator rights and no manual download."); src/ keeps the tag's sentence as the reference, so `tests/rustdiff/gen_catalogs.py` (NOPY) writes the copies and the difference is the intended entry nopy-not-installed-hint | 55388e417 |

## True as it stands (A)

| # | file:line | text | why |
|---|---|---|---|
| A1 | (moved to C12: the maintainer asked for it gone, 2026-12-06) | | |
| A2 | standard catalogs `msg.not_installed` | "The Windows runtime is not installed yet..." | "runtime" is the installed product, not an interpreter |
| A3 | src/rust/crates/car-control/src/host.rs:793 | "no pythonw.exe beside {name}: nothing is registered or started with a console interpreter, which would open a window" | `python_launcher`'s refusal, reached only where a Python version's launcher (watcher-launcher.py or auto_resume.py) stands and the host does not; that launcher is what needs pythonw.exe |
| A4 | src/rust/crates/car-bin/src/cli.rs (`autostart_missing`) | "its interpreter" / "its launcher" | said only for a value that is not the Rust host's - a Python version's, where they are true (diffs_cli holds them to v0.6.26) |
| A5 | src/rust/crates/car-brand/src/make_brand.rs:32, :1249, :1731, :1893 | comments naming scripts/build/make_brand.py, brand/shape.py | comments of the C# source car-brand generates; no person using the product reads them |
| A6 | src/gui/InstallerFlow.cs:777, :803 | `"[ok] Bundled Python"` milestones | matched against an earlier version's own installer's line (Install another version...), never shown |
| A7 | src/setup/rust/install.ps1:1773-1851, 1967-1968, 2865, 2982 | "...so the Python version was not put back", "The Python version that was installed here was put back as it was", "The Python runtime of the version this replaced was removed", ... (11 lines) | each is about the Python version a migration replaces or puts back; held by test_installer_rust_files_line's allow-list |
| A8 | src/setup/rust/install.ps1:2899-2900 | "Removed the Pythons chosen in the advanced edition, which this version does not use" / "A Python chosen ... is still in use" | printed only over an advanced Python version that had runtimes\ |
| A9 | src/setup/rust/install.ps1:2004, 2056, 2104, 2115, 2185 | "No installed runtime found...", "The installed runtime was kept so this uninstall can be retried." | "runtime" = the installed programs |
| A10 | src/rust/crates/car-control/src/diagnostics.rs:451-452 | `bundled_runtime` -> `runtime/python.exe`, `windowless_runtime` -> `runtime/pythonw.exe` | machine-read report fields (true/false: car-legacy's stand-ins are there); byte for byte |
| A11 | src/rust/crates/car-control/src/host.rs:862 | `"python": null` in the report's `system` | machine-read key; null is true (no Python) |
| A12 | src/rust/crates/car-legacy/src/lib.rs:613 | "this python.exe is the compatibility entry of a Codex Auto Resume installation; it runs only the command lines earlier versions used..." | true of the stand-in (the file name is the program's own) |
| A13 | names a program reads (no sentence): car-bin setup.rs `watcher-launcher.py`, `python.exe`, `pythonw.exe`; car-config paths.rs `auto_resume.py`; car-control host.rs `startup.python_launcher`, `pythonw.exe`, lifecycle.rs `watcher-launcher.py`; car-legacy build.rs/lib.rs program and script names; car-machine vocab_gen `python_returned`; car-platform startup.rs `BUNDLED_PYTHONW`; car-policy plug/edition.rs `.py/.pyw/.pyc`; car-surface notifier.rs `python_returned`; car-adv `python_choice`, `bootstrap.py`, `PYTHONPATH`, `python.exe`, the `advanced-python*` bridge words; src/gui/ChildTree.cs `pythonw.exe`, InstallerFlow.cs `__init__.py`, src/advanced/gui/AdvancedPage.cs `statement.py` | paths, keys and wire words, kept byte for byte by the port rule |

## Unreachable in the Rust build (B)

| # | file:line | text | why |
|---|---|---|---|
| B1 | standard catalogs `msg.python_missing` | "Python 3.13 or newer is required to run the auto-resume watcher." | said only by v0.6.26's scripts/plugin_setup.py; the Rust setup (car-bin setup.rs) has no such check |
| B2 | standard catalogs `msg.toast_python_returned`, `_start`, `_line` | "Back on the bundled Python", ... | python_choice's notice: registered, never raised (D8, P7 Q1 (a)) |
| B3 | src/advanced/rust/crates/car-adv/src/state/sql.rs:27 | "Python int too large to convert to SQLite INTEGER" | the reference's OverflowError for an integer past 64 bits, which the advanced state never holds |
| B4 | advanced catalogs: `name.python_choice`, `statement.python_choice.{does,instead,departs,risks,stop}`, `page.python.*` (35), `page.confirm.python_use`, `page.confirm.python_back`, `page.refused.python_busy` | "Run on another Python version", python.org, the bundled Python... | D8 / Q1 (a): kept, hidden, waiting, never deleted; unreachable since F1's fix (9994b4670) |

## Finding F1: python_choice offered in a Rust advanced installation - fixed, 9994b4670

P7 Q1 (a) says python_choice keeps its definition and is never offered. car-adv `product::installed()` counted
`<home>\runtime\python.exe` as "an installation" - in the Rust build car-legacy's stand-in, always there - so the
registry the runtime and the hook run held python_choice, `arming.listing()` listed it and the Advanced page drew its row
("Run on another Python version", its python.org statement). The main session ruled it a port gap against Q1 (a) and the
maintainer's 2026-10-16 "hide what cannot work" (DECISIONS.md "The product's words say what is true of the Rust build (maintainer,
2026-12-05)"). Fix: `product::installed()` answers false in the Rust build - its only callers are the two that build
the shipped registry - while `registry::on_an_installation` and `registry_for` keep the reference's meaning for a caller
that says there is a runtime (the registry diffs stay equal). Failing first: car-adv
`product::tests::a_rust_installation_lists_no_python_choice` listed python_choice last before the fix. test_rust_updown
compares the advanced-list with v0.6.26's through the intended rails (entry pyword-no-python-choice below).

## Intended differences added (the maintainer approves new ones)

| id | family / test | cases | summary |
|---|---|---|---|
| pyword-launcher-no-program | diffs_watcher_launcher / LauncherDiff.test_launcher | "supervised, no program: files", "newer state, no program: files" | launcher.log says "no watcher program to start ... with" where v0.6.26 said "no pythonw.exe to ... under" |
| pyword-no-python-choice | test_rust_updown / UpAndDown.test_the_advanced_edition_goes_up_repairs_and_comes_back_keeping_everything | "advanced-list: the capabilities listed" | the advanced-list's ids without python_choice, where v0.6.26 listed it last on an installation |
| nopy-not-installed-hint | diffs_leaves_words / CatalogsDiff.test_not_installed_hint | `msg.not_installed_hint` in each of the 22 languages | the first-run hint without its Python clause where v0.6.26 had it; maintainer 2026-12-06 ("응"); the bridge's `strings`, `setup`'s output and the catalogs' formats read the reference through this entry (tests/rustdiff/nopy.py) |

All rest on the DECISIONS.md heading "The product's words say what is true of the Rust build (maintainer, 2026-12-05)".

## Pictures that change (the main session's)

docs/images/install-motion.png and install-motion-ko.png (the scripted run, and src/gui/InstallerFlow.cs is an input); the
update preview (update-preview-ko.png, made on demand); test_screenshots' render inputs read src/gui/*.cs, so the
screenshot manifest is stale too.
