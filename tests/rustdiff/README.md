# tests/rustdiff: the differential harness

The product is written in Rust. The last release written in Python is v0.6.26, and the Rust code has to behave as it
did. This folder proves that: it gives the same input to v0.6.26 and to the Rust build and compares the two outputs byte
for byte. Where the product is meant to behave differently now, the difference is listed in `intended.json`; any other
difference is a failure.

- [Run it](#run-it)
- [What the parts are](#what-the-parts-are)
- [The families](#the-families)
- [The reference](#the-reference)
- [Read a failure](#read-a-failure)
- [Add a case](#add-a-case)
- [Intended differences](#intended-differences)
- [Generated tables](#generated-tables)
- [v0.6.26's own tests on the Rust core](#v0626s-own-tests-on-the-rust-core)
- [The soak and the baseline](#the-soak-and-the-baseline)

## Run it

From the repository root, on Windows, with the tag `v0.6.26` in the checkout (`git fetch --tags`):

```
python -X utf8 tests/rustdiff/run.py --build                    # build what the diffs need, then run every diff
python -X utf8 tests/rustdiff/run.py                            # every diff, on binaries already built
python -X utf8 tests/rustdiff/run.py -k diffs_codex -v          # only the tests whose name contains this; may be repeated
python -X utf8 tests/rustdiff/run.py --part 2/8                 # one of the parts CI runs
python -X utf8 tests/rustdiff/run.py --list-parts 8             # how the families are dealt into parts; runs nothing
```

`-k` takes a module (`diffs_store`), a class (`EngineTraceDiff`) or a test name. The whole run takes hours, so run the family
you changed and leave the rest to `.github/workflows/rustdiff.yml`.

`--build` makes release builds of `car-harness`, of the standard workspace and of the advanced edition's example programs.
Without it the binaries of the last build are used: **after a change to Rust code, build again**, or the diff judges the
old code. `CARGO_BUILD_JOBS` is 4 unless you set it. `CARGO_TARGET_DIR`, `CODEX_AR_CORE_EXE` and `CODEX_AR_HARNESS_EXE` name
binaries in another place.

| Exit code | Meaning |
|---|---|
| 0 | every case is equal or an intended difference |
| 1 | a case differs or fails, or an entry of `intended.json` is stale |
| 2 | it could not start: a binary or the reference's Python is missing, or the authoring variable is set without `--authoring` |

`--reference TAG` compares with another tag. `--no-skips` fails where a selected test was skipped. `--report FILE` writes the
outcomes and every differing case as JSON.

## What the parts are

| Part | Where | What it does |
|---|---|---|
| entry point | `run.py` | loads `diffs.py`, every `diffs_*.py` and every `*_diffs.py`, runs them, and prints the summary |
| the diffs | `diffs*.py`, `*_diffs.py` | the comparisons, as unittest cases |
| shared worlds | `leaves.py`, `codexdiff.py`, `bridgeworld.py`, `enginerun.py`, `advref.py`, ... | what the diffs of one family share: the cases' stand-in machine and the two askers; `run.py` does not load them itself |
| the reference | `reference.py`, `advref.py`, `refpython.py`, `refguard.py` | v0.6.26's packages, the Python they run on, and the guard that keeps them off this PC |
| the Rust side | `core.py`, `src/rust/crates/car-harness` | builds and starts the binaries. `car-harness serve` answers calls as lines of JSON; `car-core-stub` stands in for `codex-auto-resume.exe` |
| intended differences | `intended.json`, `intended.py`, `diffs_intended.py` | the list, its judge, and the test of the list's shape |
| generators | `gen_*.py` | Rust tables made from the reference |
| the shim and the proxies | `shim.py`, `*proxy.py`, `coreproxy/`, `advproxy/`, `rust_lanes.py`, `LEDGER` | run v0.6.26's own tests on the Rust core |
| soak and baseline | `soak.py`, `soak_advanced.py`, `baseline_*.py`, `bench_reference.py` | long runs and measurements; not diffs, so `run.py` never runs them |

The folder has no `__init__.py` and no `test*.py`, so unittest's discovery never enters it. The harness's own tests are
`tests/test_rustdiff_*.py`, `tests/test_rust_diff_ci.py` and `tests/test_rust_lanes.py`.

## The families

A family is one module. Its docstring says exactly what it compares and which cases it has.

| Modules | What they hold equal |
|---|---|
| `diffs.py` | the bridge's `defaults`, a state file of every record state, and the shim itself |
| `diffs_leaves_*`, `diffs_config_text`, `diffs_unicode16`, `diffs_languages` | the small pure parts: brand, words, dates, number and JSON text, log sentences, Unicode |
| `diffs_nesting_314`, `diffs_paths_314` | how deep JSON may nest and how paths resolve, as in the bundled Python |
| `diffs_store*` | the state store: every call's answer and every row of the file, migrations, damaged files, two programs claiming at once |
| `diffs_classify_*`, `diffs_settings_*` | the failure classifier, the gates, the continuation's text, the settings and their files, administrator keys |
| `diffs_codex_*` | the readers of Codex's files, the app server's messages, the compatibility data |
| `diffs_engine*`, `diffs_covcases_engine` | the engine, step by step: answers, log lines, notifications, sends and the whole state after each step |
| `diffs_bridge*`, `diffs_host_checks`, `diffs_mcp`, `diffs_cli` | the bridge's replies, the MCP server and the panel, the command line |
| `diffs_surface_*`, `diffs_ui_opener` | notifications, cards, the tray popup's model, links |
| `diffs_watcher_*` | the watch loop, the launcher, Diagnostics' check, Rescan |
| `platform_diffs`, `platform_registry_diffs`, `platform_live_diffs` | the Windows layer: names, quoting, registry and shortcut writers, live questions that only read |
| `diffs_covinst`, `diffs_install_retry`, `diffs_edfix` | install, update and uninstall |
| `diffs_adv*` | the advanced edition |
| the other `diffs_*` | cases that were once missed, each named in its own docstring |

Some families take a size or a selection from the environment: `CODEX_AR_ENGINE_WALKS` and `CODEX_AR_PLUG_WALKS` (random walks),
`CODEX_AR_ARMING_SCENARIOS` and `CODEX_AR_ARMING_REAL` (arming scenarios), `CODEX_AR_PLUG_ONLY` and `CODEX_AR_ADVTURNS_ONLY` (scenarios by
the start of their name).

## The reference

**The code.** `scripts/build/ref26.py` archives the commit of the local tag `v0.6.26` into a temporary cache and checks every path and
byte against a pinned digest; a missing or moved tag fails. `reference.raw()` is that tree untouched. `reference.package()` is a
copy in which only the reviewed words of the catalogs have their present values (`nu13.speak`); `diffs_leaves_words` judges those
words once. `advref.py` does the same for the advanced edition.

**The Python.** The reference runs on the runtime v0.6.26 shipped, the embeddable CPython 3.14.10 (`PYTHON_VERSION` and
`PYTHON_SHA256` in `scripts/build/make_release.py`), because nesting limits, path handling, Unicode tables and SQLite move
between versions.

```
python -X utf8 tests/rustdiff/run.py --reference-python bundled    # the default
python -X utf8 tests/rustdiff/run.py --reference-python system     # the Python that runs run.py
python -X utf8 tests/rustdiff/run.py --reference-python PATH       # a python.exe, a folder with one, or an embeddable zip
```

`CODEX_AR_REFERENCE_PYTHON` does the same. The zip is looked for at `CODEX_AR_RUNTIME_ZIP`, in this checkout's `build/cache/`, and in
the `build/cache/` of the repository's other worktrees. If it is nowhere, `python scripts/build/make_release.py` downloads and checks
it; only CI fetches it by itself. Under `system` with an older Python, `diffs_nesting_314` and `diffs_paths_314` differ by design.

Start the reference only through `reference.run`, `reference.command` or `reference.script_command` (`advref.run` and `advref.popen`
for the advanced edition). They choose the Python, put the tag's source on its path and install the guard.

**The guard.** No reference run may reach this PC's Codex or its processes. `refguard.py` runs before every reference script: the
process lookups refuse, and `CODEX_AUTO_RESUME_CODEX_EXE` points where no file is. Every home folder is a scratch one. A stand-in
that a script sets still counts. Only `platform_live_diffs.py`, whose subject is the live process table, lifts the lookups by name.
On the Rust side the `CAR_NO_REAL_*` variables do the same. `tests/test_rustdiff_refguard.py` holds these rules.

**A second Python.** To see whether a difference comes from Python itself, set `CODEX_AR_REFERENCE_TWIN=system` (or a path) and
`CODEX_AR_REFERENCE_TWIN_LOG=<folder>`. Every `reference.run` then also runs on that Python, and each call that differs is written
to `<folder>/calls.jsonl`. The verdict stays the first Python's. Use it only for cases that read.

## Read a failure

The end of a run has the summary of the intended differences, then one line for each case that differs:

```
intended differences: tests 570 EQUAL, 12 INTENDED, 1 DIFFER; cases through the rails ...
DIFFER diffs_codex_pure: PureDiff.test_labels_and_words
```

1. Run that one case again with `-v` and `--build`: `python -X utf8 tests/rustdiff/run.py --build -k test_labels_and_words -v`. A binary
   older than the source is the most common cause.
2. Read the message. It names the case and shows both answers, the reference's and Rust's.
3. Decide what it is:
   - **Rust is wrong.** Fix the Rust code. This is the usual case.
   - **The case reads something of this PC or of the moment** (a clock, a language, a path). Fix the case's world.
   - **The product is meant to differ now.** Add an [intended difference](#intended-differences).
   - **STALE.** An entry of `intended.json` names a case that is now equal or is no longer reached. Correct or remove the entry.
4. Never loosen a comparison to make a run pass.

A failure that comes and goes under load is run again alone before it is believed.

## Add a case

1. Find the family and the list of cases in its module. Most families are a list of inputs, or of steps, that both sides run;
   adding one input is enough.
2. If there is no family for it, write `diffs_<area>.py` here. `run.py` finds it by its name. Say in the docstring what it holds
   equal. Give it a list `RECORD` if it should print how many cases it compared.
3. Give both sides the same world: a scratch home, a fixed clock, a named language. Nothing may touch the real installation, the real
   Codex home, the registry or the network, and no window may open.
4. Run the reference through `reference.run` or `advref.run`, and Rust through `core.Harness`, `core.stub` or the family's own
   helper. A new Rust function needs a call in `src/rust/crates/car-harness/src/`.
5. Compare whole answers: the bytes, the exit code, the files left behind. An exception is compared by its class, and by its
   sentence where a person reads it.
6. Prove that the case can fail: break the Rust rule, build, see the case fail, and put the rule back.

Two kinds of value need a spelling of their own on the way: NaN and the infinities are sent as `{"$float": "nan"}`, `"inf"` or
`"-inf"` (`diffs.tagged`), and bytes in a store answer as `{"\u0000bytes": "<hex>"}`.

A new family has no measured time, so `--part` estimates it until CI's figures are merged into
`tests/data/rustdiff_durations.json`: `run.py --refresh-seconds FILE ...`, with the files that `--seconds` wrote.

## Intended differences

`intended.json` is a list with one entry per difference:

| Key | Value |
|---|---|
| `id` | a unique name |
| `source` | where the maintainer agreed to the difference: `file` (`AUDIT-v0628.md` or `DECISIONS.md`) and the quoted `text` |
| `family`, `test` | the module and the `Class.method` that reaches it |
| `cases` | each case's name with both answers: `{"reference": ..., "rust": ...}`; a large value is given as `{"$sha256": ...}` |
| `summary` | what a person notices, in one sentence |

A diff hands such a comparison to `intended.held(test, case, reference, rust)`, which answers:

- **EQUAL**: the answers are the same and no entry names the case.
- **INTENDED**: an entry names it, and both sides still answer exactly what the entry says.
- **DIFFER**: anything else, also when either side moved away from its entry. The test fails.
- **STALE**: an entry whose case is equal now, or whose test ran and never reached the case. The run fails.

To add or change an entry:

1. Every entry needs the maintainer's agreement. The two source files are the maintainer's records and are not in this repository, so in a
   pull request describe the difference and why it is wanted; the maintainer supplies `source`.
2. Make the change in Rust, with a test of its own.
3. Let the comparison go through `held` with a stable case name. `intended.case_name(label, case)` names a long case. A
   family that compares in its own way uses `intended.held_where_named`.
4. Run the case once without an entry. The failure shows both answers; copy them into the entry.
5. Run the family, and `run.py -k Intended`, which checks the shape of the list. Where the maintainer's records are not found
   (`CODEX_AR_PLANS` names their folder), the check of the quoted text is skipped and says so.

For an entry with many cases, `CAR_INTENDED_COLLECT=<file>` with `run.py --authoring` writes each difference that no entry names to the
file, one JSON line each, instead of failing. A run that collected something still ends with 1, and CI refuses the variable.

Never widen an entry to make a run pass.

Words need one more step. A sentence added to the bridge's `strings` is a case `word <locale> <key>` whose reference is null, and
the other bridge comparisons take out exactly those bytes first (`intended.without_added_words`). The panel's script is compared piece by
piece: `CHANGED` in `panelscript.py` names each function that moved and why, and every other piece must still be the reference's.

## Generated tables

Several Rust files are made from the reference: vocabularies, parser tables, brand data, Unicode tables. Do not edit them by hand.

```
python -X utf8 tests/rustdiff/gen_policy.py --check     # fails when a file is not what the reference gives
python -X utf8 tests/rustdiff/gen_policy.py --write     # writes the files again
```

Every `gen_*.py` has both options, and its docstring names the files it makes. The Unicode generators always run under the bundled
Python (`productpy.py`), whichever Python started them.

## v0.6.26's own tests on the Rust core

With `CODEX_AR_CORE=rust` the tests of v0.6.26 run on the Rust core. `tests/sitecustomize.py` loads `shim.py`, which replaces the
`main` of the bridge, the MCP server and the command line with one that starts the Rust binary, and the proxies replace the engine and other
classes with ones that ask Rust. `scripts/test_parts.py` does the same for its own lanes. Without the variable nothing is loaded or changed.

```
python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --files tests/test_x.py     # some files on the Rust core
python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --part 1/7 -v               # one of CI's parts
python -X utf8 tests/rustdiff/rust_lanes.py --inventory                                 # which job runs each file, and why
python -X utf8 tests/rustdiff/advproxy/ledger.py --run test_advanced_x.py               # an advanced file, on Python and on Rust
python -X utf8 tests/rustdiff/advproxy/ledger.py --pages                                # the files that open the Advanced page
```

`GREEN` in `advproxy/ledger.py` lists the advanced files that pass on both. The files that `--pages` runs are left out of the other runs:
they open a window, so use nothing else on the desktop meanwhile.

`LEDGER` is for a test that fails on Rust only because it reads something inside the Python code. It only gets shorter, and a different
answer never goes into it.

## The soak and the baseline

`soak.py` runs a real watcher on a scratch home beside a stand-in Codex, through a scripted day of events, and samples its memory:

```
python -X utf8 tests/rustdiff/soak.py --engine rust --hours 0.08 --report-dir <a folder outside the repository>
```

That is the five-minute check. `--engine python` runs v0.6.26's watcher, `--edition advanced` the advanced edition's with its
capabilities on (`soak_advanced.py`), and `--short` the run `tests/fastcheck.py` uses. The soak leaves `CAR_NO_REAL_PROCESSES` unset on
purpose: with it the watcher would not see the stand-in app's processes and would wait for the app for ever.

`baseline_all.py --out <folder>` measures v0.6.26 and the Rust build in turn: the engine's tick, the start of the watcher and of the command
line, private memory and file sizes. It writes a sheet and the raw JSON. Run it on a PC that does nothing else.
