"""The structure rules, held on the Rust tree: the twins of the Python structure tests (STANDARDS A1, A2, A3, B17, F6, F13, I15).

`src/` is still the reference and its tests (test_structural_invariants, test_layers, test_sizes, test_pwsh, test_windows)
keep running; these read what ships now, `src/rust/crates/*/src` and `src/advanced/rust/crates/*/src`, and the crates' manifests,
through tests/rustscan.py (standard library only, no cargo). What each class holds is the rule's text written for the Rust
core, in the tables below; where the tree is more than the text said when it was written, the table says so in a comment,
and a table can only shrink: an entry that no longer matches anything fails as loudly as a new site does (test_sizes' way).

Each rule's check is one function over a `Tree`. The real tests ask it of the checkout and want no finding; `ShownToFail`
asks it of the same checkout with one file changed in memory (`Tree(overrides=...)`) and wants the finding the change must
cause, so a check that stops looking cannot stay green. Nothing is built, started or written.

Not held here, and why: what a function does with an argument it is handed
(the scans read where a call sits, not where its value came from); anything in the C# programs; the Python
`runtime\\python.exe` file the setup program copies (F13's second half: a person's installation, not a source).
"""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import re
import sys
import tomllib
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)        # rustscan lives next to this file

import rustscan  # noqa: E402
from rustscan import ROOT, ScanError, Tree, dependencies  # noqa: E402

TREE = Tree(ROOT)
STD, ADV = "standard", "advanced"


def where(crate: str, rel: str, qualified: str) -> str:
    return "%s %s %s" % (crate, rel.split("/src/", 1)[-1], qualified or "(item)")


def short(rel: str) -> str:
    return rel.split("/src/", 1)[-1]


def literal(src, wanted) -> list[tuple[int, str, str]]:
    """(token index, text, enclosing function) of the string literals `wanted` (a regex or a set) accepts."""
    if isinstance(wanted, (set, frozenset, tuple, list)):
        return [(i, s, q) for i, s, q in src.strings() if s in wanted]
    return [(i, s, q) for i, s, q in src.strings() if wanted.search(s)]


def grep(workspace: str, tree: Tree, raw: str, per_file):
    """Run `per_file(crate, rel, src)` on the shipped files of a workspace whose raw text matches `raw`; its results, joined."""
    out = []
    for crate, rel, src in tree.product(workspace, containing=re.compile(raw)):
        out.extend(per_file(crate, rel, src))
    return out


def graph(tree: Tree, workspace: str, kinds=("normal", "build")) -> dict[str, set[str]]:
    """{crate: the `car-*` crates it depends on} read from the workspace's manifests."""
    out = {}
    for crate, folder in tree.crates(workspace).items():
        found = dependencies(tree.manifest(folder))
        out[crate] = {name for kind in kinds for name in found[kind] if name.startswith("car-")}
    return out


def closure(edges: dict[str, set[str]], start: str) -> set[str]:
    seen, todo = set(), [start]
    while todo:
        for nxt in edges.get(todo.pop(), ()):
            if nxt not in seen:
                seen.add(nxt)
                todo.append(nxt)
    return seen


def both_graph(tree: Tree, kinds=("normal", "build")) -> dict[str, set[str]]:
    """The two workspaces' edges in one map (the advanced crates reach the standard ones by path)."""
    edges = graph(tree, STD, kinds)
    edges.update(graph(tree, ADV, kinds))
    return edges


# ---------------------------------------------------------------------------------------------------------------------
# B17: the layers = the crate graph. These two tables are the decision; src/rust/tools/check_groundwork.py (STANDARD, ADVANCED)
# is a second writing of the same edges and I15 holds the two equal.
# ---------------------------------------------------------------------------------------------------------------------
LIBS = ("car-machine", "car-brand", "car-words", "car-config", "car-platform", "car-policy", "car-store", "car-codex",
        "car-scheduler", "car-engine", "car-surface", "car-control", "car-watcher")
STANDARD_GRAPH = {
    "car-machine": set(),
    "car-brand": set(),
    "car-deploy": {"car-machine", "car-platform"},
    # An archive put in its place by the process that has it unpacked, with the store's look at a database above car-deploy.
    # Below the control layer, Codex's readers, the engine and the watcher: the Dashboard stands on it.
    "car-place": {"car-deploy", "car-machine", "car-platform", "car-store"},
    "car-words": {"car-machine"},
    "car-config": {"car-machine"},
    "car-platform": {"car-machine"},
    "car-policy": {"car-machine", "car-words"},
    "car-legacy": {"car-platform"},
    "car-store": {"car-machine", "car-policy"},
    "car-scheduler": {"car-machine", "car-policy"},
    "car-codex": {"car-config", "car-machine", "car-platform", "car-policy"},
    "car-engine": {"car-machine", "car-policy", "car-scheduler", "car-words"},
    "car-surface": {"car-brand", "car-machine", "car-platform", "car-policy", "car-words"},
    "car-ui": {"car-brand", "car-platform", "car-words"},
    # Below car-window, car-installer uses machine JSON, catalogs and Windows drawing.
    "car-installer": {"car-brand", "car-machine", "car-platform", "car-ui", "car-words"},
    # car-window uses car-ui and brand for drawing, machine JSON for the wire, platform peers and catalogs. The setup
    # window it shows over itself for an update or another version, and answers a handover and an uninstall with, is
    # car-installer's.
    # The Dashboard puts a downloaded version in this installation's place with car-place.
    "car-window": {"car-brand", "car-installer", "car-machine", "car-place", "car-platform", "car-surface", "car-ui", "car-words"},
    # car-tray draws from surface and brand data. The core stays across the six-export DLL boundary.
    "car-tray": {"car-brand", "car-machine", "car-platform", "car-surface", "car-ui", "car-words"},
    "car-control": {"car-brand", "car-codex", "car-config", "car-machine", "car-platform", "car-policy", "car-store",
                    "car-surface", "car-words"},
    "car-watcher": {"car-codex", "car-config", "car-control", "car-engine", "car-machine", "car-platform", "car-policy",
                    "car-scheduler", "car-store", "car-surface", "car-words"},
    "car-bin": {"car-config", "car-control", "car-deploy", "car-machine", "car-place", "car-platform", "car-policy", "car-store",
                "car-surface",
                "car-watcher", "car-words"},
    "car-host": {"car-control", "car-machine", "car-policy", "car-watcher"},
    # Dev only (publish = false, "Dev-only differential harness"): it drives every crate for tests/rustdiff, and no crate
    # depends on it - held below. car-host since `bench host` (4781debcf), as
    # check_groundwork.py has it.
    # The one-file Setup: car-installer's window and silent run over the installation car-bin binds.
    "car-setup": {"car-bin", "car-installer", "car-machine", "car-platform"},
    "car-harness": {"car-bin", "car-brand", "car-codex", "car-config", "car-control", "car-engine", "car-host",
                    "car-machine", "car-platform", "car-policy", "car-scheduler", "car-store", "car-surface",
                    "car-watcher", "car-words"},
}
ADVANCED_GRAPH = {
    "car-adv": set(LIBS) | {"car-adv-machine", "car-adv-platform", "car-adv-policy", "car-adv-store",
                             "car-adv-codex", "car-adv-control", "car-adv-courier", "car-adv-hook"},
    "car-adv-machine": {"car-machine"},
    "car-adv-hook": {"car-adv-machine", "car-codex", "car-machine", "car-platform", "car-policy"},
    "car-adv-codex": {"car-adv-machine", "car-adv-platform", "car-adv-policy", "car-adv-store", "car-codex",
                     "car-config", "car-control", "car-machine", "car-platform", "car-policy", "car-store",
                     "car-surface"},
    "car-adv-control": {"car-adv-codex", "car-adv-courier", "car-adv-hook", "car-adv-machine", "car-adv-platform",
                        "car-adv-policy", "car-adv-store", "car-codex", "car-config", "car-control", "car-machine",
                        "car-platform", "car-policy", "car-store", "car-words"},
    "car-adv-courier": {"car-adv-machine", "car-adv-platform", "car-adv-policy", "car-adv-store", "car-codex",
                        "car-config", "car-machine", "car-platform", "car-words"},
    "car-adv-store": {"car-adv-machine", "car-adv-platform", "car-adv-policy", "car-config", "car-machine",
                     "car-platform", "car-policy", "car-store"},
    "car-adv-platform": {"car-adv-machine", "car-machine", "car-platform"},
    "car-adv-policy": {"car-adv-machine", "car-codex", "car-config", "car-machine",
                       "car-platform", "car-policy", "car-words"},
    "car-adv-window": {"car-window", "car-ui", "car-surface", "car-brand", "car-machine", "car-platform", "car-words"},
    "car-adv-bin": {"car-adv", "car-bin", "car-platform"},
    "car-adv-host": {"car-adv", "car-host", "car-platform", "car-policy"},
}
# A crate may depend only on crates of a lower rank: the layers, bottom first. Pure data and words (0); what reads one kind
# of outside thing (1: config, the Windows platform); decisions over them (2); the stores, readers and surfaces that use a
# decision (3); the engine and the control layer (4); the watcher that holds them (5); the programs and the host (6);
# the dev harness (7). Advanced composition (8) sits above its libraries and below its programs (9).
RANK = {
    "car-machine": 0, "car-brand": 0, "car-deploy": 2,
    "car-words": 1, "car-config": 1, "car-platform": 1,
    "car-policy": 2, "car-legacy": 2,
    "car-store": 3, "car-scheduler": 3, "car-codex": 3, "car-surface": 3, "car-ui": 3,
    "car-engine": 4, "car-control": 4, "car-place": 4,
    "car-watcher": 5, "car-installer": 5,
    "car-bin": 6, "car-host": 6, "car-window": 6, "car-tray": 6, "car-setup": 7, "car-harness": 7,
    "car-adv-machine": 1, "car-adv-platform": 2, "car-adv-policy": 4, "car-adv-hook": 4, "car-adv-store": 5, "car-adv-codex": 6, "car-adv-courier": 6,
    "car-adv-control": 7, "car-adv": 8,
    "car-adv-bin": 9, "car-adv-host": 9, "car-adv-window": 9,
}
DEV_ONLY = {"car-harness"}
# What the engine must not reach, by name in its manifest and its source (B17: no sqlite3, ctypes, subprocess).
ENGINE_FORBIDDEN_CRATES = {"rusqlite", "car-store", "car-platform", "windows", "windows-sys"}
ENGINE_FORBIDDEN_WORDS = {"rusqlite", "car_store", "car_platform", "unsafe", "extern"}
# B17 as written: the engine reaches Codex only through its injected adapters and names no Codex-reading crate - no
# dependency on car-codex of any kind, and no file of car-engine that names car_codex. The split moved the three that did
# (seam.rs's reader over LocalSource and transport.rs's backend went to car-watcher's join/codex.rs, where the engine is
# wired; detect.rs asks its Source for car-codex's pure payload readers), so the set is empty and any file is a finding.
ENGINE_CODEX_CRATES = {"car-codex"}
ENGINE_CODEX_FILES: set[str] = set()
# B17: car-machine "depends on no crate of ours, only on indexmap, serde_json and serde, which serde_json is built on"
# (serde for the one-pass JSON reader).
MACHINE_THIRD_PARTY = {"indexmap", "serde", "serde_json"}


def b17_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    std, adv = graph(tree, STD), graph(tree, ADV)
    if std != STANDARD_GRAPH:
        found.append("standard crate graph differs from the decided one: " + _diff(std, STANDARD_GRAPH))
    if adv != ADVANCED_GRAPH:
        found.append("advanced crate graph differs from the decided one: " + _diff(adv, ADVANCED_GRAPH))
    edges = {**std, **adv}
    for crate in sorted(set(edges) - set(RANK)):
        found.append("%s has no layer in RANK" % crate)
    for crate in sorted(set(RANK) - set(edges)):
        found.append("RANK names %s, which is no crate here" % crate)
    for crate, wanted in sorted(edges.items()):
        for dep in sorted(wanted):
            if crate in RANK and dep in RANK and RANK[dep] >= RANK[crate]:
                found.append("%s (layer %d) depends upward or sideways on %s (layer %d)"
                             % (crate, RANK[crate], dep, RANK[dep]))
    # No crate of the standard workspace names the advanced one, and nothing depends on the dev harness.
    for crate in std:
        for dep in sorted(d for d in std[crate] if d.startswith("car-adv")):
            found.append("%s depends on %s: the standard workspace never names the advanced one" % (crate, dep))
    every_kind = both_graph(tree, ("normal", "build", "dev"))
    for crate, deps in sorted(every_kind.items()):
        for dep in sorted(deps & DEV_ONLY):
            found.append("%s depends on the dev-only %s" % (crate, dep))
    for crate in set(adv) - {"car-adv", "car-adv-bin", "car-adv-host"}:
        for dep in sorted(every_kind[crate] - ADVANCED_GRAPH.get(crate, set())):
            found.append(f"{crate} has an unreviewed dependency on {dep} (including dev)")
    for crate in set(adv) - {"car-adv-bin", "car-adv-host"}:
        root = tree.crates(ADV)[crate] + "/src/lib.rs"
        if not re.search(r"(?m)^#!\[forbid\(unsafe_code\)\]$", tree.read(root)):
            found.append(f"{root} must forbid unsafe code")
    # The engine: no store, no platform, no database, no Windows call, no process, no unsafe code - in the manifest or the source.
    engine_folder = tree.crates(STD)["car-engine"]
    declared = dependencies(tree.manifest(engine_folder))
    for kind in ("normal", "build"):
        for dep in sorted(declared[kind] & ENGINE_FORBIDDEN_CRATES):
            found.append("car-engine depends on %s" % dep)
    for kind in ("normal", "build", "dev"):
        for dep in sorted(declared[kind] & ENGINE_CODEX_CRATES):
            found.append("car-engine has a %s dependency on %s, a crate that reads Codex" % (kind, dep))
    codex_files = set()
    for crate, rel, src in tree.product(STD, only={"car-engine"}):
        for word in sorted(src.words() & ENGINE_FORBIDDEN_WORDS):
            found.append("car-engine/%s names %s" % (short(rel), word))
        for i, token in enumerate(src.tokens):
            if token.kind == "id" and token.text == "windows" and src.tokens[i + 1:i + 3] and \
                    [t.text for t in src.tokens[i + 1:i + 3]] == [":", ":"]:
                found.append("car-engine/%s names the windows crate" % short(rel))
            if token.kind == "id" and token.text == "process" and i and src.tokens[i - 1].text == ":":
                found.append("car-engine/%s names std::process" % short(rel))
        if "car_codex" in src.words():
            codex_files.add(short(rel))
    if codex_files != ENGINE_CODEX_FILES:
        found.append("car-engine files naming car_codex: %s, expected %s (the engine reaches Codex through its seam alone)"
                     % (sorted(codex_files), sorted(ENGINE_CODEX_FILES)))
    # The UI (the surfaces, the programs) never import Codex's readers: no dependency, and no mention.
    for crate in ("car-surface", "car-bin", "car-installer", "car-window", "car-tray"):
        for kind in ("normal", "build", "dev"):
            if "car-codex" in dependencies(tree.manifest(tree.crates(STD)[crate]))[kind]:
                found.append("%s has a %s dependency on car-codex" % (crate, kind))
        for _crate, rel, src in tree.product(STD, only={crate}):
            if "car_codex" in src.words():
                found.append("%s/%s names car_codex" % (crate, short(rel)))
    # The domain layer is pure: car-machine depends on indexmap, serde_json and serde and on no crate of ours, in its source too.
    machine = dependencies(tree.manifest(tree.crates(STD)["car-machine"]))
    if machine["normal"] != MACHINE_THIRD_PARTY or machine["build"]:
        found.append("car-machine depends on %s (build %s), expected %s" % (sorted(machine["normal"]),
                                                                          sorted(machine["build"]), sorted(MACHINE_THIRD_PARTY)))
    for _crate, rel, src in tree.product(STD, only={"car-machine"}):
        for word in sorted(w for w in src.words() if w.startswith("car_")):
            found.append("car-machine/%s names %s" % (short(rel), word))
    # Windows' own calls: only car-platform declares them, here by manifest as the other crates never name the crates.
    for workspace in (STD, ADV):
        for crate, folder in tree.crates(workspace).items():
            if crate == "car-platform":
                continue
            declared = dependencies(tree.manifest(folder))
            for kind in declared:
                for dep in sorted(declared[kind] & {"windows", "windows-sys", "winapi"}):
                    found.append("%s depends on %s: Windows calls live in car-platform" % (crate, dep))
    # Only car-platform's spawn.rs starts a process.
    starters = process_start_sites(tree)
    if starters != {("car-platform", "spawn.rs")}:
        found.append("a process is started from %s, not only car-platform's spawn.rs" % sorted(starters))
    return found


def _diff(got: dict, want: dict) -> str:
    parts = []
    for crate in sorted(set(got) | set(want)):
        if got.get(crate) != want.get(crate):
            parts.append("%s: has %s, decided %s" % (crate, sorted(got.get(crate, ["<no crate>"])),
                                                    sorted(want.get(crate, ["<undecided>"]))))
    return "; ".join(parts)


START_WORDS = {"CreateProcessW", "CreateProcessA", "CreateProcessAsUserW", "ShellExecuteW", "ShellExecuteA", "ShellExecuteExW",
               "ShellExecuteExA", "WinExec"}


def process_start_sites(tree: Tree) -> set[tuple[str, str]]:
    """(crate, file) of every shipped source that makes a process: a Windows start call, or std's `Command` (a type no crate
    here has any use of). The two workspaces; the dev harness is no product."""
    out = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"Command|CreateProcess|ShellExecute|WinExec")):
            if crate in DEV_ONLY:
                continue
            tokens = src.tokens
            if src.words() & START_WORDS or any(
                    t.text == "Command" and [u.text for u in tokens[i + 1:i + 4]] == [":", ":", "new"] for i, t in enumerate(tokens)):
                out.add((crate, short(rel)))
    return out


# ---------------------------------------------------------------------------------------------------------------------
# A1: only the watcher sends. A2: one send channel. A3: exact canonical UUID.
# ---------------------------------------------------------------------------------------------------------------------
SEND_CALLS = {"send", "send_within", "send_shared", "worker_send"}
# A1 as written: every message is handed on by Engine::dispatch. A send site is a call of a send-family method whose first two
# arguments name a thread (or `worker_send()`, the closure that does the send on a worker); each must sit in the call tree of
# a dispatch entry below. Engine::dispatch is the reference's `dispatch(row, ...)`; dispatch_record is the same function asked
# with `record=True` (a record of the plug's own, P2); dispatch_measurement is a measurement's one send (the advanced edition's
# m2b-try, v0.6.27-beta: the Goal channel tried on a throwaway conversation, asked through the plug as the watcher asks it).
# The check (`undispatched`) reads the call graph by name: a site's function is a dispatch entry, a send-family method of a
# seam (its own callers are send sites, checked the same way; who may define one is SEND_DEFINERS), or a function every one of
# whose callers is one of these in turn. A function nobody calls, or one called from outside the tree, is a finding.
DISPATCH_ENTRIES = {
    "car-engine dispatch.rs Engine::dispatch",
    "car-engine measurement.rs Engine::dispatch_measurement",
    "car-engine plugrecords.rs Engine::dispatch_record",
}
# Send sites no dispatch entry reaches, by design, each with why. None now: MQR's add (Backend::send_within on
# the probe's throwaway conversation, the second route it measures) now has a dispatch entry.
# It goes through Engine::dispatch_measurement, as m2b-try's is - through measure_route_send.rs's
# RoutePlug, whose one channel is that Backend. Only shrinks: an entry that is no longer a send site fails.
UNDISPATCHED_BY_DESIGN: dict[str, str] = {}
# Where a function named `send` that takes a `thread_id` is defined (the code a send path runs through): car-codex's Backend,
# car-engine's seam and its caught wrapper, the watcher's adapter over car-codex's Backend (B17: the engine's adapters live
# in join/codex.rs, where the engine is wired) and its refusing stand-in for a home with no backend, and the advanced
# edition's channels (measure_route_send.rs's RouteChannel: core's Backend on the second route, the channel MQR's plug names).
SEND_DEFINERS = {
    "car-codex transport/mod.rs Backend::send", "car-engine caught.rs Caught::send", "car-engine seam.rs Arc::send",
    "car-watcher join/codex.rs Transport::send", "car-watcher reading.rs NoBackend::send",
    "car-adv engine/chat.rs ChatChannel::send", "car-adv engine/goal.rs GoalChannel::send",
    "car-adv engine/goal.rs GoalHands::send", "car-adv engine/markerfree.rs (item)",
    "car-adv engine/markerfree.rs MarkerFreeChannel::send", "car-adv engine/promptqueue.rs ImageChannel::send",
    "car-adv measure_route_send.rs RouteChannel::send",
}
# The plug is asked for its sender (P5) by the dispatch entries alone, once each; the rest are the hook's own delegations:
# Guarded::sender_question is the plug's guard around the question, AdvancedPlug hands it to its runtime, whose hook asks the
# armed capability, and
# measure.rs's TriedPlug is the one-capability plug a measurement hands Engine::dispatch_measurement.
# The plug's question and the capability's own.
SENDER_CALLS = {"sender_question", "sender"}
SENDER_ASKED = DISPATCH_ENTRIES | {
    "car-policy plug/typed.rs Guarded::sender_question", "car-adv plug/hooks.rs AdvancedPlug::sender_question",
    "car-adv runtime/ask/question.rs SenderQuestion::put", "car-adv measure.rs TriedPlug::sender_question",
}
# Crates from which the engine and the advanced crate - the only code that can hand a send on - must not be reachable: the
# control layer (the bridge, the MCP server's commands), the surfaces (popup, card, notifications) and everything below them.
NO_SEND_PATH = ("car-deploy", "car-control", "car-surface", "car-ui", "car-installer", "car-window", "car-tray", "car-brand", "car-words", "car-config", "car-store", "car-machine", "car-policy",
                "car-platform", "car-scheduler", "car-codex", "car-legacy")
SEND_CAPABLE = {"car-engine", "car-adv", "car-adv-bin", "car-adv-host"}
# Who may depend on car-engine: the watcher that runs it, the advanced crate that plugs into it, and the dev harness.
ENGINE_DEPENDENTS = {"car-watcher", "car-adv", "car-harness"}
# Calls restricted in core, including the separate reader's three read-only methods.
FORBIDDEN_EVERYWHERE = ("inject_items", "thread/inject_items", "thread/start")
FORBIDDEN_IN_CORE = ("turn/start", "turn/steer", "thread/resume", "thread/queue/add", "thread/queue/list",
                     "thread/turns/list", "thread/items/list")
# The reader may only list.
CORE_MAY_SPELL = {
    "car-codex appserver/reads.rs (item)": {"thread/turns/list", "thread/items/list", "thread/queue/list"},
    "car-codex appserver/mod.rs (item)": {"thread/queue/add"},
    "car-codex schema/mod.rs (item)": {"thread/resume", "turn/start", "thread/queue/add"},
    "car-bin cli.rs engine_words": {"thread/queue/add"},
    "car-control ownreport/evidence.rs (item)": {"thread/queue/add"},
    "car-watcher cliengine.rs (item)": {"thread/queue/add"},
}
ADVANCED_MAY_SPELL = {
    # (package, file under src) -> the functions that may spell a writing call; "" for data. The tables of methods and the schema
    # check, the headless run (a turn it starts itself), the open session's resume, the restore fallback, and every
    # measurement (measure*.rs: a measurement drives a scratch conversation on purpose).
    ("car-adv-codex", "autocheck.rs"): {""}, ("car-adv-codex", "codex/protocol.rs"): {""},
    ("car-adv", "measure.rs"): {"m2b", "m3", "m6", "m7"},
    ("car-adv", "measure_held.rs"): {"add_all", "add_one", "m4", "mc1", "mqg", "mqo", "msteer"},
    ("car-adv", "measure_history.rs"): {"m3b", "mx"},
    ("car-adv", "measure_looks.rs"): {"ordinary_continuation"},
    ("car-adv", "measure_scratch.rs"): {"mb2", "mf", "mimg", "resumed_model"},
    ("car-adv", "measure_stage4.rs"): {"m6b"},
    ("car-adv-codex", "codex/headless.rs"): {"HeadlessRun::start_turn", "HeadlessRun::run", "restore"},
    ("car-adv-codex", "codex/session.rs"): {"Session::submit"}, ("car-adv", "engine/fallback.rs"): {"Restore::run"},
    # The two channels that queue a message for a conversation through the Codex client's own queue call.
    ("car-adv", "engine/goal.rs"): {""}, ("car-adv", "engine/markerfree.rs"): {""},
}


def _is_thread_send(src, index: int, name: str, count: int) -> bool:
    if name == "worker_send":
        return count == 0
    arguments = src.argument_tokens(index + 1)[:2]
    return any(t.kind == "id" and "thread" in t.text.lower() for argument in arguments for t in argument)


def send_sites(tree: Tree, workspace: str) -> set[str]:
    def each(crate, rel, src):
        return [where(crate, rel, q) for i, name, count, q in src.calls(SEND_CALLS) if _is_thread_send(src, i, name, count)]
    return set(grep(workspace, tree, r"send", each))


def definers(tree: Tree, workspace: str) -> set[str]:
    out = set()
    for crate, rel, src in tree.product(workspace, containing=re.compile(r"fn send\b")):
        for fn in src.fns:
            header = {t.text for t in src.tokens[fn.start:fn.body_start] if t.kind == "id"}
            if fn.name == "send" and header & {"thread_id", "LaunchGuard"}:
                out.add(where(crate, rel, "%s::%s" % (fn.owner, fn.name) if fn.owner else "(item)"))
    return out


def sender_asks(tree: Tree, workspace: str) -> set[str]:
    return set(grep(workspace, tree, r"\.sender(_question)?\(",
                    lambda c, r, s: [where(c, r, q) for _i, _n, _k, q in s.calls(SENDER_CALLS)]))


def dispatch_entries(tree: Tree) -> set[str]:
    """Engine's functions named `dispatch` or `dispatch_*` in car-engine that ask the plug for its sender (P5): what
    DISPATCH_ENTRIES must be, both ways (`dispatch_lock`, a field's reader, asks nothing)."""
    out = set()
    for crate, rel, src in tree.product(STD, only={"car-engine"}, containing=re.compile(r"fn dispatch")):
        asks = {src.holder[i] for i, _n, _k, _q in src.calls(SENDER_CALLS)}
        out |= {where(crate, rel, "Engine::" + fn.name) for number, fn in enumerate(src.fns)
                if fn.owner == "Engine" and (fn.name == "dispatch" or fn.name.startswith("dispatch_")) and number in asks}
    return out


def callers_of(tree: Tree, name: str) -> set[str]:
    """Every function of the two workspaces' shipped code (not the dev harness) that calls a function named `name`: a method
    call `.name(`, a path call `::name(` or a plain `name(` - by name, so two functions of one name share their callers."""
    out = set()
    pattern = re.compile(r"\b%s\s*\(" % re.escape(name))
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=pattern):
            if crate in DEV_ONLY:
                continue
            tokens = src.tokens
            for i in range(len(tokens) - 1):
                if tokens[i].kind == "id" and tokens[i].text == name and tokens[i + 1].text == "(" and \
                        (i == 0 or tokens[i - 1].text != "fn"):
                    out.add(where(crate, rel, src.qualified(i)))
    return out


def _function_of(site: str) -> str:
    return site.split(" ", 2)[2].rsplit("::", 1)[-1]


def undispatched(tree: Tree) -> list[str]:
    """A1 as written: every send site no dispatch entry reaches, with the callers that lie outside the tree."""
    known: dict[str, bool] = {}

    def reached(site: str, path: tuple) -> bool:
        if site in DISPATCH_ENTRIES:
            return True
        name = _function_of(site)
        if name in SEND_CALLS:
            return True                  # a seam's own hand-over: whoever calls it is a send site, held the same way
        if site in known:
            return known[site]
        if site in path or name == "(item)":
            return False                 # a cycle with no entry in it, or a send outside any function
        callers = callers_of(tree, name) - {site}
        known[site] = bool(callers) and all(reached(caller, path + (site,)) for caller in sorted(callers))
        return known[site]

    found = []
    sites = set()
    for workspace in (STD, ADV):
        sites |= {s for s in send_sites(tree, workspace) if not s.startswith("car-harness")}
    for site in sorted(set(UNDISPATCHED_BY_DESIGN) - sites):
        found.append("%s is no send site now: take it off UNDISPATCHED_BY_DESIGN" % site)
    for workspace in (STD, ADV):
        for site in sorted(s for s in send_sites(tree, workspace) if not s.startswith("car-harness")):
            if site in UNDISPATCHED_BY_DESIGN or reached(site, ()):
                continue
            outside = sorted(c for c in callers_of(tree, _function_of(site)) - {site} if not reached(c, (site,)))
            found.append("a message is handed to Codex from %s, which no dispatch entry reaches (%s)"
                         % (site, "called from " + ", ".join(outside) if outside else "nothing calls it"))
    return found


def a1_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    entries = dispatch_entries(tree)
    for entry in sorted(entries - DISPATCH_ENTRIES):
        found.append("%s is a dispatch entry the rule does not name" % entry)
    for entry in sorted(DISPATCH_ENTRIES - entries):
        found.append("%s is no function now: take it off DISPATCH_ENTRIES" % entry)
    found.extend(undispatched(tree))
    got = {d for d in definers(tree, STD) | definers(tree, ADV) if not d.startswith("car-harness")}
    for site in sorted(got - SEND_DEFINERS):
        found.append("a send function is defined at %s" % site)
    for site in sorted(SEND_DEFINERS - got):
        found.append("%s defines no send now: take it off the table" % site)
    asks = {a for a in sender_asks(tree, STD) | sender_asks(tree, ADV) if not a.startswith("car-harness")}
    if asks != SENDER_ASKED:
        found.append("the plug is asked for its sender at %s, expected %s" % (sorted(asks), sorted(SENDER_ASKED)))
    # Engine::dispatch binds `sender` once, from the plug, for core's own backend.
    seen = False
    for _crate, rel, src in tree.product(STD, only={"car-engine"}):
        if short(rel) != "dispatch.rs":
            continue
        seen = True
        fns = [fn for fn in src.fns if fn.name == "dispatch" and fn.owner == "Engine"]
        if len(fns) != 1:
            found.append("Engine::dispatch is %d functions in dispatch.rs" % len(fns))
            continue
        body = src.tokens[fns[0].body_start:fns[0].body_end + 1]
        # `let sender = self.plug.sender_question(..)` (or `let mut sender`): once, and from the plug.
        lets = [i for i, t in enumerate(body[:-2]) if t.text == "let" and "sender" in (body[i + 1].text, body[i + 2].text)]
        bound = " ".join(t.text for t in body[lets[0]:lets[0] + 12]) if lets else ""
        if len(lets) != 1 or "self . plug . sender_question (" not in bound:
            found.append("Engine::dispatch binds `sender` %d times, or not from self.plug.sender_question(..): %r" % (len(lets), bound))
    if not seen:
        found.append("car-engine has no dispatch.rs")
    # The crate graph gives the control layer, the surfaces and everything below no way to the engine or the advanced crate.
    edges = both_graph(tree)
    for crate in NO_SEND_PATH:
        reach = closure(edges, crate)
        for capable in sorted(reach & SEND_CAPABLE):
            found.append("%s reaches %s, which can hand a send on" % (crate, capable))
    for crate, deps in sorted(both_graph(tree, ("normal", "build", "dev")).items()):
        if "car-engine" in deps and crate not in ENGINE_DEPENDENTS:
            found.append("%s depends on car-engine; only %s may" % (crate, sorted(ENGINE_DEPENDENTS)))
    # No call that writes into a conversation is spelled outside the places that make one.
    may_spell_used = set()
    for workspace, words in ((STD, FORBIDDEN_EVERYWHERE + FORBIDDEN_IN_CORE), (ADV, FORBIDDEN_EVERYWHERE)):
        spelled = set(words)
        for crate, rel, src in tree.product(workspace, containing=re.compile("inject_items|thread/|turn/")):
            for _i, text, qualified in src.strings():
                for word in spelled:
                    if word in text:
                        site = where(crate, rel, qualified)
                        if workspace == STD and word in CORE_MAY_SPELL.get(site, ()):
                            may_spell_used.add((site, word))
                            continue
                        found.append("%s spells %r" % (site, word))
    for site, words in sorted(CORE_MAY_SPELL.items()):
        for word in sorted(words):
            if (site, word) not in may_spell_used:
                found.append("%s spells %r no more: take it off CORE_MAY_SPELL" % (site, word))
    for crate, rel, src in tree.product(ADV, containing=re.compile(r"thread/resume|turn/start|turn/steer|thread/queue/add")):
        for _i, text, qualified in src.strings():
            if not re.search(r"thread/resume|turn/start|turn/steer|thread/queue/add", text):
                continue
            inside = short(rel)
            if qualified not in ADVANCED_MAY_SPELL.get((crate, inside), set()):
                found.append("%s spells a call that writes into a conversation: %r" % (where(crate, rel, qualified), text[:40]))
    return found


# A2: one send channel.
QUEUE_ARGV_FUNCTIONS = {"car-codex transport/mod.rs Backend::send_argv", "car-codex transport/mod.rs Backend::queue_interface_ok"}
MESSAGE_ARGUMENT = re.compile(r"^\s*--message(?:=.*)?\s*$|\bqueue\s+(?:\S+\s+)*?--message\b")
# Where the word `--message` is spelled as an argument: the flags `codex queue --help` must still offer, the one argv, and
# the length check that measures what the argv will be (no process).
MESSAGE_SITES = {"car-codex transport/mod.rs (item)", "car-codex transport/mod.rs Backend::send_argv",
                 "car-policy classify/continuation.rs fits_command_line"}
# The App Server's allowlist, and where `thread/queue/delete` is spelled in core: the allowlist, the one call that deletes our
# queued message, and the compatibility check's list of methods it must still find.
PROTOCOL_METHODS = ["initialize", "account/rateLimits/read", "thread/queue/delete"]
DELETE_SITES = {"car-codex appserver/mod.rs (item)", "car-codex transport/mod.rs Backend::delete_queue",
                "car-codex compat/probes.rs api_checks",
                # The queue schema judge, which wants the engine's schema to offer the delete
                # beside the add (QUEUE_DELETE) before the second route is used
                "car-codex schema/mod.rs (item)"}
SEND_ENTRIES = {"send", "send_within", "send_shared"}
# The way from the three entries to send_start: send,
# send_within and send_shared make their start ready before the guard and run it in the guard: all go through ready_start,
# the one caller of send_start (the CLI route; the App Server's add is its other arm).
SEND_CHAIN = {"send_start": {"car-codex transport/route.rs Backend::ready_start"},
              "ready_start": {"car-codex transport/mod.rs Backend::send",
                              "car-codex transport/mod.rs Backend::send_within",
                              "car-codex transport/mod.rs Backend::send_shared"}}


def _fns_named(src, name):
    return [fn for fn in src.fns if fn.name == name]


def _calls_in(src, fn, names=None):
    return [(i, n) for i, n, _c, _q in src.calls(names) if fn.body_start < i < fn.body_end and src.holder[i] == src.fns.index(fn)]


def _starter_names(tree: Tree) -> set[str]:
    src = tree.source("src/rust/crates/car-platform/src/spawn.rs")
    names = {fn.name for fn in src.fns if "Spawn" in {t.text for t in src.tokens[fn.start:fn.body_start]}}
    return names


def a2_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    # `queue` as an argument next to an option, in a function: the send's argv and the --help probe, nowhere else.
    spelling = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r'"queue"')):
            if crate in DEV_ONLY:
                continue
            by_function: dict[str, list[str]] = {}
            for _i, text, qualified in src.strings():
                by_function.setdefault(qualified, []).append(text)
            for qualified, texts in by_function.items():
                if "queue" in texts and any(t.startswith("--") for t in texts):
                    spelling.add(where(crate, rel, qualified))
    if spelling != QUEUE_ARGV_FUNCTIONS:
        found.append("`queue` is an argument beside an option in %s, expected %s" % (sorted(spelling), sorted(QUEUE_ARGV_FUNCTIONS)))
    # `--message` as an argument.
    message = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"--message")):
            if crate not in DEV_ONLY:
                message |= {where(crate, rel, q) for _i, text, q in src.strings() if MESSAGE_ARGUMENT.search(text)}
    if message != MESSAGE_SITES:
        found.append("`--message` is spelled as an argument in %s, expected %s" % (sorted(message), sorted(MESSAGE_SITES)))
    # The one function that starts the send, and the ways into it.
    transport = tree.source("src/rust/crates/car-codex/src/transport/mod.rs")
    starters = _starter_names(tree)
    if not {"start_listed_guarded", "start_listed", "start_detached", "run"} <= starters:
        found.append("car-platform's spawn.rs no longer has the starters this test knows: %s" % sorted(starters))
    makers = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"send_argv")):
            for number, fn in enumerate(src.fns):
                names = {n for _i, n, _c, q in src.calls() if src.holder[_i] == number}
                if "send_argv" in names and names & starters:
                    makers.add(where(crate, rel, "%s::%s" % (fn.owner, fn.name)))
    if makers != {"car-codex transport/mod.rs Backend::send_start"}:
        found.append("a function builds the send's argv and starts a process: %s, expected only Backend::send_start" % sorted(makers))
    callers = {name: set() for name in ("send_argv", *SEND_CHAIN)}
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"send_argv|send_start|ready_start")):
            for i, name, _c, q in src.calls(set(callers)):
                callers[name].add(where(crate, rel, q))
    if callers["send_argv"] != {"car-codex transport/mod.rs Backend::send_preflight", "car-codex transport/mod.rs Backend::send_start"}:
        found.append("send_argv is called from %s" % sorted(callers["send_argv"]))
    for name, wanted in SEND_CHAIN.items():
        if callers[name] != wanted:
            found.append("%s is called from %s, expected only %s on the way from the three entries %s" % (
                name, sorted(callers[name]), sorted(wanted), sorted(SEND_ENTRIES)))
    # No shell: the transport names none, and builds no command line string of its own.
    for fn in transport.fns:
        if fn.name in ("send_start", "send_argv", "queue_interface_ok"):
            for i in range(fn.body_start, fn.body_end):
                token = transport.tokens[i]
                if token.kind == "str" and token.text.lower() in ("cmd", "cmd.exe", "/c", "/k", "sh", "bash", "powershell", "pwsh"):
                    found.append("%s spells the shell word %r" % (fn.name, token.text))
    # The App Server's allowlist, and the delete.
    appserver = tree.source("src/rust/crates/car-codex/src/appserver/mod.rs")
    methods = []
    for number, token in enumerate(appserver.tokens):
        if token.kind == "id" and token.text == "PROTOCOL_METHODS" and appserver.tokens[number - 1].text == "const":
            close = appserver.pairs[next(k for k in range(number, len(appserver.tokens)) if appserver.tokens[k].text == "[" and
                                         appserver.tokens[k - 1].text == "=")]
            start = next(k for k in range(number, len(appserver.tokens)) if appserver.tokens[k].text == "[" and
                         appserver.tokens[k - 1].text == "=")
            methods = [t.text for t in appserver.tokens[start:close] if t.kind == "str"]
            break
    if methods != PROTOCOL_METHODS:
        found.append("the App Server allowlist is %s, expected %s" % (methods, PROTOCOL_METHODS))
    deletes = set()
    for workspace in (STD,):
        deletes |= set(grep(workspace, tree, r"thread/queue/delete",
                            lambda c, r, s: [where(c, r, q) for _i, t, q in s.strings() if t == "thread/queue/delete"]))
    if deletes != DELETE_SITES:
        found.append("`thread/queue/delete` is spelled in %s, expected %s" % (sorted(deletes), sorted(DELETE_SITES)))
    return found


# A3: exact canonical UUID.
def _plain_calls(src, fn, wanted: str) -> list[int]:
    """Token indices of `wanted(` (a plain, method or path call) inside a function's body."""
    return [i for i in range(fn.body_start, fn.body_end)
            if src.tokens[i].text == wanted and src.tokens[i + 1].text == "(" and src.tokens[i - 1].text != "fn"]


def a3_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    lasts = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"--last")):
            lasts |= {where(crate, rel, q) for _i, t, q in src.strings() if "--last" in t}
    if lasts != {"car-bin cli.rs canonical_thread_id"}:
        found.append("`--last` is spelled in %s, expected only the refusal in car-bin's canonical_thread_id" % sorted(lasts))
    transport = tree.source("src/rust/crates/car-codex/src/transport/mod.rs")
    by_name = {fn.name: fn for fn in transport.fns if fn.owner == "Backend"}
    missing = [name for name in ("send_preflight", "delete_queue", "send_start", "send", "send_within", "send_shared")
               if name not in by_name]
    if missing:
        return found + ["car-codex's Backend has no %s" % ", ".join(missing)]
    # The check comes first: the id is proved canonical before the argv is built.
    preflight = by_name["send_preflight"]
    checks, built = _plain_calls(transport, preflight, "canonical_uuid"), _plain_calls(transport, preflight, "send_argv")
    if not checks:
        found.append("Backend::send_preflight does not check the conversation id with canonical_uuid")
    elif built and min(built) < min(checks):
        found.append("Backend::send_preflight builds the argv before it checks the id")
    # Every way to a started send goes through that check first.
    for entry in sorted(SEND_ENTRIES):
        fn = by_name[entry]
        asked = _plain_calls(transport, fn, "send_preflight")
        started = [i for name in SEND_CHAIN for i in _plain_calls(transport, fn, name)]
        if not asked:
            found.append("Backend::%s does not ask send_preflight (the id check)" % entry)
        elif started and min(started) < min(asked):
            found.append("Backend::%s starts the send before send_preflight" % entry)
    # The delete proves both ids canonical before it opens the server.
    delete = by_name["delete_queue"]
    checks = _plain_calls(transport, delete, "canonical_uuid")
    opened = [i for i in range(delete.body_start, delete.body_end)
              if transport.tokens[i].text == "open" and transport.tokens[i - 1].text == ":"]
    if len(checks) != 2 or not opened or max(checks) > min(opened):
        found.append("Backend::delete_queue must check the thread id and the queue id (2 canonical_uuid calls) before it opens the server")
    # The send's argv is `queue --thread <id> --message=<text>` (and --remote unix://): no title, project, folder or recency option.
    argv_strings = {t.text for fn in transport.fns if fn.name == "send_argv"
                    for t in transport.tokens[fn.body_start:fn.body_end] if t.kind == "str"}
    if argv_strings != {"queue", "--thread", "--message={prompt}", "--remote", "unix://"}:
        found.append("the send's argv spells %s" % sorted(argv_strings))
    return found


# ---------------------------------------------------------------------------------------------------------------------
# F6: the processes the product starts.
# ---------------------------------------------------------------------------------------------------------------------
# PowerShell command lines. F6: "PowerShell by its full path with constant scripts", said once:
# car-platform's pwsh.rs has ONE builder of every PowerShell command line, `argv` (the
# `-Command <constant>` line, values in the environment, and the `-File <script this product ships>` lines of the Apps
# entry's uninstall, the setup program's handover, the compatibility refresh and the advanced update check), and ONE
# place PowerShell's path is spelled, `under` (Windows PowerShell 5.1 under a Windows folder; each caller names its folder
# as its reference read it, none looks on PATH). A switch of a PowerShell line, or the path, spelled anywhere else is a
# second builder or a second lookup.
POWERSHELL_BUILDER = "car-platform pwsh.rs argv"
POWERSHELL_LOOKUP = "car-platform pwsh.rs under"
POWERSHELL_SWITCHES = {"-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "-File", "-Command"}
POWERSHELL_PATH_WORDS = {"windowspowershell", "powershell.exe"}
PWSH_RUN_CALLS: set[str] = set()  # none since v0.6.31: what they started is started through WMI itself


def f6_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    starters = process_start_sites(tree)
    if starters != {("car-platform", "spawn.rs")}:
        found.append("a process is made in %s; only car-platform's spawn.rs may" % sorted(starters))
    spawn = tree.source("src/rust/crates/car-platform/src/spawn.rs")
    created = {spawn.qualified(i) for i, t in enumerate(spawn.tokens) if t.kind == "id" and t.text == "CreateProcessW"}
    if not created:
        found.append("car-platform's spawn.rs no longer calls CreateProcessW")
    lines, paths, runs, encoded = set(), set(), set(), []
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"-No|-ExecutionPolicy|-File|-Command|-[eE]|"
                                                                             r"(?i:powershell)|Encoded|pwsh")):
            if crate in DEV_ONLY:
                continue
            for i, text, q in src.strings():
                site = where(crate, rel, q)
                if text in POWERSHELL_SWITCHES:
                    lines.add(site)
                    if site != POWERSHELL_BUILDER:
                        found.append("a PowerShell command line is built at %s (it spells %s): F6 has one builder, %s - "
                                     "call car_platform::pwsh::argv" % (site, text, POWERSHELL_BUILDER))
                if text.lower() in POWERSHELL_PATH_WORDS:
                    paths.add(site)
                    if site != POWERSHELL_LOOKUP:
                        found.append("the PowerShell path is spelled at %s (%s): F6 has one lookup, %s - call "
                                     "car_platform::pwsh::under" % (site, text, POWERSHELL_LOOKUP))
                if text.lower().startswith(("-enc", "-ec", "-e ")) or text.lower() in ("-e", "-ec") or "encodedcommand" in text.lower():
                    encoded.append(site)
                if text == "-Command" and site != POWERSHELL_BUILDER:
                    found.append("%s hands PowerShell a script text outside pwsh.rs" % site)
            for i, name, _n, q in src.calls({"run"}):
                if [t.text for t in src.tokens[i - 3:i]] == ["pwsh", ":", ":"]:
                    runs.add(where(crate, rel, q))
    found.extend("%s builds an encoded PowerShell command (issue #65)" % site for site in encoded)
    if POWERSHELL_BUILDER not in lines:
        found.append("%s builds no PowerShell line now: the one builder is gone or renamed" % POWERSHELL_BUILDER)
    if POWERSHELL_LOOKUP not in paths:
        found.append("%s spells no PowerShell path now: the one lookup is gone or renamed" % POWERSHELL_LOOKUP)
    for site in sorted(runs - PWSH_RUN_CALLS):
        found.append("pwsh::run is called from %s: its script must be proved a constant, then add it to the table" % site)
    for site in sorted(PWSH_RUN_CALLS - runs):
        found.append("%s calls no pwsh::run now: take it off the table" % site)
    # The scripts are constants: the builder hands its script (or the script file's path) on as one argument, and no
    # format!/concat of a value goes into the line; script_argv, the `-Command` line, is the builder's and nothing more.
    pwsh = tree.source("src/rust/crates/car-platform/src/pwsh.rs")
    for name in ("argv", "script_argv"):
        fns = [fn for fn in pwsh.fns if fn.name == name]
        if len(fns) != 1 or any(t.text in ("format", "concat") for t in pwsh.tokens[fns[0].body_start:fns[0].body_end]):
            found.append("pwsh.rs's %s is not one function that hands its script on untouched" % name)
    return found


# ---------------------------------------------------------------------------------------------------------------------
# F13: no interpreter ships.
# ---------------------------------------------------------------------------------------------------------------------
# Crates that embed or drive a language runtime. None may be a dependency of the product, in a manifest or in a lock file.
INTERPRETER_CRATES = {"pyo3", "pyo3-ffi", "cpython", "python3-sys", "rustpython", "rustpython-vm", "rustpython-parser", "mlua",
                      "rlua", "rhai", "boa_engine", "deno_core", "v8", "rusty_v8", "rquickjs", "quick-js", "wasmtime", "wasmer",
                      "dyon", "gluon", "piccolo", "starlark", "inline-python", "pyembed", "pyoxidizer"}
PYTHON_FILE = re.compile(r"\bpythonw?(?:\.exe)?$", re.I)
# Where a file name `python.exe` / `pythonw.exe` is spelled in product code, and what it does there. None starts one.
INTERPRETER_NAMES = {
    "car-bin setup.rs installed": "reads whether both stand-ins are in an installation",
    "car-control diagnostics.rs Control::installation": "lists them in the installation report",
    "car-control host/system.rs SystemHost::python_launcher": "looks for the stand-in beside the program, and says so when it is not there",
    "car-legacy lib.rs Program::file_name": "the stand-ins' own names",
    "car-deploy home.rs payload": "two compatibility files checked for presence only, never launched",
    "car-platform startup.rs (item)": "the path a value Windows runs later may still name (BUNDLED_PYTHONW)",
}


# Every start of an engine asks whether another account could change its file, and holds it then (car-codex pairing/held.rs):
# the crates that talk to one start a process nowhere else. run_to_end is handed a program that is held, or PowerShell.
ENGINE_CRATES = {"car-codex", "car-adv-codex"}
ENGINE_STARTS = {"car-codex pairing/held.rs start_engine", "car-codex transport/mod.rs Backend::send_start",
                 "car-codex transport/output.rs run_to_end"}
# Codex updates itself by moving that file: only the two starts hold it, and neither waits for what it started.
ENGINE_HOLDS = {"car-codex pairing/held.rs start_engine", "car-codex transport/mod.rs Backend::send_start"}


def engine_start_findings(tree: Tree) -> list[str]:
    starters = {"start_listed", "start_listed_guarded", "start_detached", "start_inheriting_nothing", "launch"}
    sites, holds = set(), set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile("|".join(sorted(starters | {"hold_engine"})))):
            # every call, a plain `hold_engine(...)` too, which `calls` leaves out
            holds |= {where(crate, rel, src.qualified(i)) for i, token in enumerate(src.tokens[:-1])
                      if token.text == "hold_engine" and src.tokens[i + 1].text == "(" and src.tokens[i - 1].text != "fn"}
            if crate in ENGINE_CRATES:
                sites |= {where(crate, rel, q) for _i, _name, _c, q in src.calls(starters)}
    found = []
    if sites != ENGINE_STARTS:
        found.append("an engine is started in %s, expected only %s" % (sorted(sites), sorted(ENGINE_STARTS)))
    if holds != ENGINE_HOLDS:
        found.append("an engine is held in %s, expected only %s" % (sorted(holds), sorted(ENGINE_HOLDS)))
    return found


def f13_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    for workspace in (STD, ADV):
        for crate, folder in tree.crates(workspace).items():
            manifest = tree.manifest(folder)
            for kind, names in dependencies(manifest).items():
                for name in sorted(names & INTERPRETER_CRATES):
                    found.append("%s has a %s dependency on %s, an interpreter" % (crate, kind, name))
            for binary in manifest.get("bin", []):
                if PYTHON_FILE.search(binary.get("name", "")) and crate != "car-legacy":
                    found.append("%s builds a program named %s: only car-legacy makes the stand-ins" % (crate, binary["name"]))
        lock = tomllib.loads(tree.read(WORKSPACES_ROOT[workspace] + "/Cargo.lock"))
        packages = {p["name"] for p in lock.get("package", [])}
        if len(packages) < 10:
            found.append("%s/Cargo.lock lists %d packages: not read" % (WORKSPACES_ROOT[workspace], len(packages)))
        for name in sorted(packages & INTERPRETER_CRATES):
            found.append("%s/Cargo.lock locks %s, an interpreter" % (WORKSPACES_ROOT[workspace], name))
    legacy = tree.crates(STD)["car-legacy"]
    bins = {b["name"] for b in tree.manifest(legacy).get("bin", [])}
    if bins != {"python", "pythonw"}:
        found.append("car-legacy builds %s, expected the two stand-ins python and pythonw" % sorted(bins))
    named = set()
    for workspace in (STD, ADV):
        for crate, rel, src in tree.product(workspace, containing=re.compile(r"python", re.I)):
            if crate in DEV_ONLY:
                continue
            for i, text, q in src.strings():
                if re.search(r"(?:^|[\\/])pythonw?\.exe$|^pythonw?\.exe$", text) or text in ("python.exe", "pythonw.exe"):
                    named.add(where(crate, rel, q))
                    number = src.holder[i]
                    if number >= 0 and src.calls(None) and any(
                            n in ("start_listed", "start_listed_guarded", "start_detached", "start_inheriting_nothing", "launch")
                            for _j, n, _c, _q in src.calls() if src.holder[_j] == number):
                        found.append("%s names an interpreter and starts a process" % where(crate, rel, q))
    for site in sorted(named - set(INTERPRETER_NAMES)):
        found.append("a program file python(w).exe is named at %s: not one the table knows" % site)
    for site in sorted(set(INTERPRETER_NAMES) - named):
        found.append("%s names no python(w).exe now: take it off the table" % site)
    # The stand-ins accept only published command lines: the one function of car-legacy that starts a process takes a Plan,
    # a Plan is made in one place (plan(), from line_for over the ACCEPTED table) and entry() plans before it runs.
    lib = tree.source("src/rust/crates/car-legacy/src/lib.rs")
    starters = _starter_names(tree)
    starting = sorted({lib.fns[lib.holder[i]].name for i, name, _c, _q in lib.calls(starters) if lib.holder[i] >= 0})
    if starting != ["run"]:
        found.append("car-legacy starts a process in %s, expected only run()" % starting)
    plan_made = {lib.fns[lib.holder[i]].name for i, t in enumerate(lib.tokens)
                 if t.text == "Plan" and lib.tokens[i + 1].text == "{" and lib.holder[i] >= 0 and lib.tokens[i - 1].text != "struct"}
    if plan_made != {"plan"}:
        found.append("a Plan is made in %s, expected only plan()" % sorted(plan_made))
    plan_fn = next((fn for fn in lib.fns if fn.name == "plan"), None)
    if plan_fn is None or not _plain_calls(lib, plan_fn, "line_for"):
        found.append("plan() no longer asks line_for (the ACCEPTED table)")
    entry = next((fn for fn in lib.fns if fn.name == "entry"), None)
    if entry is None:
        found.append("car-legacy has no entry()")
    else:
        first = {name: min(_plain_calls(lib, entry, name) or [10**9]) for name in ("plan", "run")}
        if first["plan"] >= first["run"] or first["run"] == 10**9:
            found.append("entry() does not plan before it runs (plan at %s, run at %s)" % (first["plan"], first["run"]))
    return found


WORKSPACES_ROOT = rustscan.WORKSPACES


# ---------------------------------------------------------------------------------------------------------------------
# I15: one scanner, imports downward (decided edges), the archives' sizes said.
# ---------------------------------------------------------------------------------------------------------------------
# I15 has no Rust module ceiling, but the list of
# shipped Rust files over the Python budget of 700 lines may only shrink: tests/data/rust_long_files.json pins each one
# (its path from the root -> its lines, inline tests included, as they were). A file not on the list over 700 lines, or a
# listed one past its pin, fails; a listed one that shrank passes, and the test says to lower its pin or take it off.
LONG_LINES = 700
LONG_FILES = "tests/data/rust_long_files.json"


def _load_groundwork(tree: Tree):
    spec = importlib.util.spec_from_loader("check_groundwork_for_i15", loader=None)
    module = importlib.util.module_from_spec(spec)
    module.__dict__["__file__"] = str(tree.root / "src" / "rust" / "tools" / "check_groundwork.py")
    exec(compile(tree.read("src/rust/tools/check_groundwork.py"), "src/rust/tools/check_groundwork.py", "exec"), module.__dict__)
    return module


def line_counts(tree: Tree) -> dict[str, int]:
    """{file: its lines} of every shipped source of both workspaces (the dev harness is no product)."""
    out = {}
    for workspace in (STD, ADV):
        for crate, folder in tree.crates(workspace).items():
            if crate in DEV_ONLY:
                continue
            for rel in tree.product_files(folder):
                out[rel] = len(tree.read(rel).splitlines())
    return out


def long_file_findings(tree: Tree) -> tuple[list[str], list[str]]:
    """(findings, notes): the long files against their pins; a note is a pin a writer may lower, never a failure."""
    try:
        pinned = json.loads(tree.read(LONG_FILES))
    except (ScanError, ValueError) as error:
        return ["%s cannot be read: %s" % (LONG_FILES, error)], []
    if not isinstance(pinned, dict) or not all(
            isinstance(v, int) and not isinstance(v, bool) and v > LONG_LINES for v in pinned.values()):
        return ["%s is not {path: lines over %d}" % (LONG_FILES, LONG_LINES)], []
    found, notes = [], []
    counts = line_counts(tree)
    for rel, lines in sorted(counts.items()):
        if rel not in pinned and lines > LONG_LINES:
            found.append("%s has %d lines, over %d, and is not on %s: the list of long Rust files may only shrink "
                         "(I15) - split it" % (rel, lines, LONG_LINES, LONG_FILES))
        elif rel in pinned and lines > pinned[rel]:
            found.append("%s grew to %d lines past its pin of %d in %s: a long Rust file may only shrink (I15) - "
                         "split it, or move what you added elsewhere" % (rel, lines, pinned[rel], LONG_FILES))
    for rel, pin in sorted(pinned.items()):
        if rel not in counts:
            notes.append("%s is pinned in %s but is gone: take it off" % (rel, LONG_FILES))
        elif counts[rel] <= LONG_LINES:
            notes.append("%s has %d lines now: take it off %s" % (rel, counts[rel], LONG_FILES))
        elif counts[rel] < pin:
            notes.append("%s shrank to %d lines: lower its pin in %s from %d" % (rel, counts[rel], LONG_FILES, pin))
    return found, notes


def i15_findings(tree: Tree) -> list[str]:
    found: list[str] = []
    # One scanner: car-platform's golden.rs reads every crate's src/ and examples/ for anything that makes a process.
    golden = tree.read("src/rust/crates/car-platform/tests/golden.rs")
    scanner = re.search(r"fn only_the_starter_makes_a_command\(\)\s*\{(.*?)\n\}\n", golden, re.S)
    if not scanner:
        found.append("car-platform/tests/golden.rs has no only_the_starter_makes_a_command (the one scanner)")
    else:
        body = scanner.group(1)
        for needle in ('"src"', '"examples"', "read_dir(crates)", "Command::new", "CreateProcessW", "ShellExecute", "spawn.rs"):
            if needle not in body:
                found.append("the one scanner (golden.rs) no longer has %s" % needle)
    # Decided edges: check_groundwork.py's two tables are the ones written above, and the checks run on CI.
    groundwork = _load_groundwork(tree)
    if {k: set(v) for k, v in groundwork.STANDARD.items()} != STANDARD_GRAPH:
        found.append("check_groundwork.py's STANDARD edges differ from this test's: " + _diff(groundwork.STANDARD, STANDARD_GRAPH))
    if {k: set(v) for k, v in groundwork.ADVANCED.items()} != ADVANCED_GRAPH:
        found.append("check_groundwork.py's ADVANCED edges differ from this test's: " + _diff(groundwork.ADVANCED, ADVANCED_GRAPH))
    if groundwork.ADVANCED_RANK != {name: RANK[name] for name in ADVANCED_GRAPH}:
        found.append("check_groundwork.py's advanced ranks differ from RANK")
    ran = [name for name in ("rust.yml", "test.yml") if tree.exists(".github/workflows/" + name) and
           "check_groundwork" in tree.read(".github/workflows/" + name)]
    if not ran:
        found.append("no workflow runs src/rust/tools/check_groundwork.py")
    # Cargo refuses a cycle, and so does this: no crate reaches itself.
    for crate in sorted(both_graph(tree)):
        if crate in closure(both_graph(tree), crate):
            found.append("%s depends on itself through a cycle" % crate)
    # The Rust crates have no module ceiling and the archives no size limit (the maintainer, 2026-12-26): every release run
    # says what they weigh, so growth is seen.
    if "--weigh" not in tree.read(".github/workflows/release.yml"):
        found.append("release.yml no longer says what the archives weigh (--weigh)")
    found.extend(long_file_findings(tree)[0])
    return found


# ---------------------------------------------------------------------------------------------------------------------
# The tests.
# ---------------------------------------------------------------------------------------------------------------------
class OneSenderTests(unittest.TestCase):
    """STANDARDS A1: only the watcher sends; the control layer, bridge, MCP server, popup and card have no send path."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(a1_findings(TREE), [])

    def test_the_scan_found_the_send_path_it_is_about(self):
        self.assertIn("car-engine dispatch.rs Engine::dispatch", send_sites(TREE, STD))
        self.assertIn("car-watcher join/codex.rs shared_send", send_sites(TREE, STD))
        self.assertIn("car-adv engine/goal.rs GoalChannel::send", send_sites(TREE, ADV))
        self.assertIn("car-codex transport/mod.rs Backend::send", definers(TREE, STD))
        self.assertEqual(dispatch_entries(TREE), DISPATCH_ENTRIES)
        # The measurement's send is the engine's now: its probe calls the entry and hands nothing on itself.
        self.assertIn("car-adv measure.rs m2b_try", callers_of(TREE, "dispatch_measurement"))


class OneSendChannelTests(unittest.TestCase):
    """STANDARDS A2: one send channel - `codex queue --thread <uuid> --message=<text>`, started by one function."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(a2_findings(TREE), [])

    def test_the_scan_found_the_functions_it_is_about(self):
        transport = TREE.source("src/rust/crates/car-codex/src/transport/mod.rs")
        self.assertEqual({fn.name for fn in transport.fns if fn.owner == "Backend"} & {
            "send", "send_within", "send_shared", "send_start", "send_argv", "queue_interface_ok", "delete_queue"},
            {"send", "send_within", "send_shared", "send_start", "send_argv", "queue_interface_ok", "delete_queue"})


class ExactConversationTests(unittest.TestCase):
    """STANDARDS A3: a conversation is its exact canonical UUID; never --last, a title, a project, a folder or recency."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(a3_findings(TREE), [])


class LayerTests(unittest.TestCase):
    """STANDARDS B17: the layers are fixed - the crate dependency graph, written out in STANDARD_GRAPH and ADVANCED_GRAPH."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(b17_findings(TREE), [])

    def test_every_crate_is_in_the_decided_graph(self):
        self.assertEqual(set(TREE.crates(STD)), set(STANDARD_GRAPH))
        self.assertEqual(set(TREE.crates(ADV)), set(ADVANCED_GRAPH))


class OnePowerShellPlaceTests(unittest.TestCase):
    """STANDARDS F6: every process through car-platform's one starter; PowerShell by full path with constant scripts."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(f6_findings(TREE), [])


class NoInterpreterTests(unittest.TestCase):
    """STANDARDS F13: no interpreter ships; car-legacy's stand-ins accept only the published command lines."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(f13_findings(TREE), [])


class EngineStartTests(unittest.TestCase):
    """An engine another account could change is started in no way that does not ask first."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(engine_start_findings(TREE), [])


class SafetyScansAndSizesTests(unittest.TestCase):
    """STANDARDS I15: one scanner, imports downward over decided edges, and the Rust archives' sizes said."""

    def test_the_rule_holds_on_the_rust_tree(self):
        self.assertEqual(i15_findings(TREE), [])

    def test_the_long_files_list_may_only_shrink(self):
        found, notes = long_file_findings(TREE)
        self.assertEqual(found, [])
        if notes:   # a pin a writer may lower: said, not failed
            sys.stderr.write("\n%s: %s\n" % (LONG_FILES, "; ".join(notes)))
        self.assertGreater(len(line_counts(TREE)), 100, "the scan counted almost nothing")


class ScannerTests(unittest.TestCase):
    """What the checks stand on: the tokeniser and the cutting of test-only items, on planted source."""

    SOURCE = r'''
    // b.send(thread, a, c) in a line comment
    /* nested /* b.send(thread, a, c) */ still a comment */
    const RAW: &str = r#"say "queue" --message"#;
    impl<T: Clone> Tr for a::Holder<T> {
        fn send(&self, thread_id: &str, words: &str, guard: &G) -> u8 { let c = 'x'; self.go(thread_id, 'a', words); 1 }
    }
    #[cfg(test)]
    mod tests { fn only_in_tests() { b.send(thread, a, c); } }
    #[test]
    fn also_a_test() { b.send(thread, a, c); }
    #[cfg(not(test))]
    fn real() { x.send(thread, 1); }
    thread_local! { static X: u8 = 0; }
    #[cfg(test)]
    thread_local! { static Y: u8 = 0; }
    fn after() { z.worker_send(); }
    '''

    def setUp(self):
        self.src = rustscan.Source(self.SOURCE, "planted.rs")

    def test_comments_and_test_items_are_not_code(self):
        self.assertEqual(sorted(fn.name for fn in self.src.fns), ["after", "real", "send"])
        self.assertEqual([(name, count) for _i, name, count, _q in self.src.calls({"send", "worker_send"})],
                         [("send", 2), ("worker_send", 0)])

    def test_a_raw_string_is_one_literal_and_its_quotes_are_not_code(self):
        self.assertEqual([text for _i, text, q in self.src.strings() if q == ""], ['say "queue" --message'])

    def test_a_function_is_named_with_the_type_its_impl_is_for(self):
        self.assertEqual([self.src.qualified(i) for i, name, _c, _q in self.src.calls({"go"})], ["Holder::send"])

    def test_a_test_only_field_ends_at_its_comma_and_the_code_after_it_is_read(self):
        fields = ("struct Held { kept: u8, #[cfg(test)] made: Map<u8, u8>, also: u8, #[cfg(test)] last: usize }\n"
                  "impl Held { fn go(&self) { a.send(thread); } }\n"
                  "fn arms(x: u8) { match x { #[cfg(test)] 1 => b.send(thread), _ => c.send(thread, 1) } }\n"
                  "#[cfg(test)] fn bound<T>() where T: Copy, u8: Into<T> { d.send(thread); }\n")
        src = rustscan.Source(fields, "planted.rs")
        words = [t.text for t in src.tokens if t.kind == "id"]
        self.assertEqual([w for w in ("kept", "made", "Map", "also", "last", "bound") if w in words], ["kept", "also"])
        self.assertEqual([count for _i, _n, count, _q in src.calls({"send"})], [1, 2])

    def test_the_arguments_of_a_call_are_counted_not_the_commas_inside_them(self):
        src = rustscan.Source("fn f() { a.send(thread, (1, 2), [3, 4], g(5, 6)); b.send(); c.send(x,); }", "planted.rs")
        self.assertEqual([count for _i, _n, count, _q in src.calls({"send"})], [4, 0, 1])

    def test_a_manifest_names_its_dependencies_whatever_the_table(self):
        text = ("[dependencies]\na = { path = 'x' }\nb = '1'\n[dev-dependencies]\nc = '1'\n[target.'cfg(windows)'.dependencies]\nd = { package = 'e', version = '1' }\n")
        found = dependencies(rustscan.parse_manifest(text.replace("'", chr(34)), "planted"))
        self.assertEqual(found, {"normal": {"a", "b", "e"}, "build": set(), "dev": {"c"}})


# ---------------------------------------------------------------------------------------------------------------------
# Each check shown to fail: the checkout with one file changed in memory, and the finding the change must cause.
# ---------------------------------------------------------------------------------------------------------------------
def changed(rel: str, old: str, new: str) -> Tree:
    text = TREE.read(rel)
    assert old in text, "the text this mutation changes is not in %s any more: %r" % (rel, old)
    return Tree(ROOT, {rel: text.replace(old, new, 1)}, base=TREE)


def appended(rel: str, text: str) -> Tree:
    return Tree(ROOT, {rel: TREE.read(rel) + "\n" + text + "\n"}, base=TREE)


class ShownToFail(unittest.TestCase):
    """A check that cannot fail proves nothing: each of these breaks the thing one check holds and wants the check to say so."""

    def assertFinding(self, findings: list[str], *words: str):
        text = "\n".join(findings)
        self.assertTrue(findings, "the check found nothing in the broken tree")
        for word in words:
            self.assertIn(word, text)

    def test_a_renamed_crate_fails_loudly_and_is_not_skipped(self):
        tree = changed("src/rust/crates/car-engine/Cargo.toml", 'name = "car-engine"', 'name = "car-engine-renamed"')
        for check in (a1_findings, a2_findings, a3_findings, b17_findings, f6_findings, f13_findings, i15_findings):
            with self.subTest(check.__name__), self.assertRaises(ScanError):
                check(tree)

    def test_a1_a_send_from_the_control_layer(self):
        tree = appended("src/rust/crates/car-control/src/lib.rs",
                        "fn leak(backend: &Backend, thread_id: &str) { backend.send(thread_id, &words, &guard); }")
        self.assertFinding(a1_findings(tree), "car-control lib.rs leak")

    def test_a1_a_send_in_the_engine_beside_the_dispatch_entries(self):
        start = "    fn attempt_once(&mut self, rec: &Rec) -> Res<()> {\n"
        tree = changed("src/rust/crates/car-engine/src/dispatch.rs", start,
                       start + '        let thread_id = rec.thread();\n'
                       '        let _ = self.backend.send(thread_id, &Str::from("x"), &MeasurementGuard);\n')
        self.assertFinding(a1_findings(tree), "car-engine dispatch.rs Engine::attempt_once, which no dispatch entry reaches")

    def test_a1_the_measurement_sending_by_itself_again(self):
        rel = "src/advanced/rust/crates/car-adv/src/measure.rs"
        entry = "let told = car_engine::Engine::dispatch_measurement("
        text = TREE.read(rel)
        self.assertIn(entry, text)
        text = text.replace(entry, "let _ = try_by_itself(channel, &probe);\n        " + entry, 1)
        text += "\nfn try_by_itself(channel: &dyn Channel, thread_id: &str) -> Value { channel.send(thread_id, &Str::new(M2B_PROMPT), None) }\n"
        tree = Tree(ROOT, {rel: text}, base=TREE)
        self.assertFinding(a1_findings(tree), "car-adv measure.rs try_by_itself, which no dispatch entry reaches",
                           "(called from car-adv measure.rs m2b_try)")

    def test_a1_a_dispatch_entry_the_rule_does_not_name(self):
        tree = changed("src/rust/crates/car-engine/src/plugrecords.rs", "    fn dispatch_record(&mut self",
                       "    fn dispatch_other(&mut self, r: &Value) { let _ = self.plug.sender_question(r.into()); }\n    fn dispatch_record(&mut self")
        self.assertFinding(a1_findings(tree), "Engine::dispatch_other is a dispatch entry the rule does not name")

    def test_a1_an_edge_from_the_control_layer_to_the_engine(self):
        manifest = "src/rust/crates/car-control/Cargo.toml"
        tree = changed(manifest, "[dependencies]\n", '[dependencies]\ncar-engine = { path = "../car-engine" }\n')
        self.assertFinding(a1_findings(tree), "car-control reaches car-engine")

    def test_a1_a_conversation_writing_call_in_a_surface(self):
        tree = appended("src/rust/crates/car-surface/src/lib.rs", 'const WRITE: &str = "turn/start";')
        self.assertFinding(a1_findings(tree), "car-surface lib.rs", "turn/start")

    def test_a1_a_second_ask_of_the_plug(self):
        tree = appended("src/rust/crates/car-watcher/src/lib.rs", "fn again(plug: &Plug, record: &Value) { plug.sender_question(record.into()); }")
        self.assertFinding(a1_findings(tree), "the plug is asked for its sender")

    def test_a2_a_second_argv_for_the_queue(self):
        tree = appended("src/rust/crates/car-watcher/src/lib.rs",
                        'fn other(t: &str) -> Vec<String> { vec!["queue".into(), "--thread".into(), t.into()] }')
        self.assertFinding(a2_findings(tree), "`queue` is an argument beside an option")

    def test_a2_the_message_argument_spelled_elsewhere(self):
        tree = appended("src/rust/crates/car-bin/src/lib.rs", 'fn other(m: &str) -> String { format!("--message={m}") }')
        self.assertFinding(a2_findings(tree), "`--message` is spelled as an argument")

    def test_a2_a_second_function_that_starts_the_send(self):
        extra = ('fn second(&self) { let s = Spawn::new(self.send_argv("x", "y", false)); SystemStarter.start_listed(&s); }')
        tree = changed("src/rust/crates/car-codex/src/transport/mod.rs", "impl Backend {", "impl Backend {\n    " + extra)
        self.assertFinding(a2_findings(tree), "builds the send's argv and starts a process")

    def test_a2_the_app_server_allowed_to_write_a_turn(self):
        tree = changed("src/rust/crates/car-codex/src/appserver/mod.rs", '"thread/queue/delete",', '"thread/queue/delete", "turn/start",')
        self.assertFinding(a2_findings(tree), "the App Server allowlist")

    def test_a3_the_id_check_removed_from_the_send(self):
        tree = changed("src/rust/crates/car-codex/src/transport/mod.rs", "canonical_uuid(thread_id)?;\n            let text = match prompt",
                       "let text = match prompt")
        self.assertFinding(a3_findings(tree), "send_preflight")

    def test_a3_last_spelled_to_pick_a_conversation(self):
        tree = appended("src/rust/crates/car-bin/src/lib.rs", 'const PICK: &str = "--last";')
        self.assertFinding(a3_findings(tree), "`--last` is spelled")

    def test_a3_a_recency_option_in_the_argv(self):
        tree = changed("src/rust/crates/car-codex/src/transport/mod.rs", '"--thread".to_owned(),', '"--thread".to_owned(), "--last".to_owned(),')
        self.assertFinding(a3_findings(tree), "the send's argv spells")

    def test_b17_an_upward_edge(self):
        tree = changed("src/rust/crates/car-codex/Cargo.toml", "[dependencies]\n", '[dependencies]\ncar-engine = { path = "../car-engine" }\n')
        self.assertFinding(b17_findings(tree), "car-codex", "car-engine")

    def test_b17_the_engine_reaching_the_store(self):
        tree = changed("src/rust/crates/car-engine/Cargo.toml", "[dependencies]\n", '[dependencies]\ncar-store = { path = "../car-store" }\n')
        self.assertFinding(b17_findings(tree), "car-engine depends on car-store")

    def test_b17_the_engine_naming_codex_again(self):
        tree = appended("src/rust/crates/car-engine/src/detect.rs", "use car_codex::payload::detect as read_again;")
        self.assertFinding(b17_findings(tree), "car-engine files naming car_codex: ['detect.rs']")

    def test_b17_the_engine_depending_on_codex_again(self):
        tree = changed("src/rust/crates/car-engine/Cargo.toml", "[dependencies]\n", '[dependencies]\ncar-codex = { path = "../car-codex" }\n')
        self.assertFinding(b17_findings(tree), "car-engine has a normal dependency on car-codex", "standard crate graph differs")

    def test_b17_a_surface_importing_codex(self):
        tree = changed("src/rust/crates/car-surface/Cargo.toml", "[dependencies]\n", '[dependencies]\ncar-codex = { path = "../car-codex" }\n')
        self.assertFinding(b17_findings(tree), "car-surface")

    def test_b17_a_process_started_outside_the_one_starter(self):
        tree = appended("src/rust/crates/car-config/src/lib.rs", 'fn go() { let _ = std::process::Command::new("x"); }')
        self.assertFinding(b17_findings(tree), "a process is started from")

    def test_f6_a_second_process_maker(self):
        tree = appended("src/rust/crates/car-control/src/lib.rs", 'fn go() { let _ = std::process::Command::new("x"); }')
        self.assertFinding(f6_findings(tree), "a process is made in")

    def test_f6_a_new_powershell_command_line(self):
        tree = appended("src/rust/crates/car-surface/src/lib.rs", 'fn line() -> Vec<&\'static str> { vec!["-NoProfile", "-File"] }')
        self.assertFinding(f6_findings(tree), "a PowerShell command line is built at car-surface lib.rs line")

    def test_f6_a_script_text_outside_pwsh(self):
        tree = appended("src/rust/crates/car-bin/src/lib.rs", 'const SWITCH: &str = "-Command";')
        self.assertFinding(f6_findings(tree), "script text outside pwsh.rs")

    def test_f6_an_encoded_command(self):
        tree = appended("src/rust/crates/car-bin/src/lib.rs", 'const SWITCH: &str = "-EncodedCommand";')
        self.assertFinding(f6_findings(tree), "encoded PowerShell command")

    def test_f6_a_second_builder_beside_the_first(self):
        tree = appended("src/rust/crates/car-platform/src/addremove.rs",
                        'fn line(p: &str) -> Vec<String> { vec![p.into(), "-NoLogo".into(), "-ExecutionPolicy".into()] }')
        self.assertFinding(f6_findings(tree), "a PowerShell command line is built at car-platform addremove.rs line",
                           "one builder")

    def test_f6_a_second_builder_inside_pwsh(self):
        tree = appended("src/rust/crates/car-platform/src/pwsh.rs",
                        'pub fn file_argv(s: &str, f: &str) -> Vec<String> { vec![s.into(), "-NoProfile".into(), "-File".into(), f.into()] }')
        self.assertFinding(f6_findings(tree), "built at car-platform pwsh.rs file_argv (it spells -NoProfile)")

    def test_f6_a_second_lookup(self):
        tree = appended("src/rust/crates/car-bin/src/lib.rs",
                        'fn shell(root: &Path) -> PathBuf { root.join("System32").join("WindowsPowerShell") }')
        self.assertFinding(f6_findings(tree), "the PowerShell path is spelled at car-bin lib.rs shell", "one lookup")
        tree = appended("src/rust/crates/car-codex/src/compat/evaluator.rs", 'const SHELL: &str = "PowerShell.exe";')
        self.assertFinding(f6_findings(tree), "the PowerShell path is spelled at car-codex compat/evaluator.rs")

    def test_f6_the_one_builder_and_lookup_renamed(self):
        tree = changed("src/rust/crates/car-platform/src/pwsh.rs", "pub fn argv(", "pub fn line(")
        self.assertFinding(f6_findings(tree), "car-platform pwsh.rs argv builds no PowerShell line now")
        tree = changed("src/rust/crates/car-platform/src/pwsh.rs", "pub fn under(", "pub fn below(")
        self.assertFinding(f6_findings(tree), "car-platform pwsh.rs under spells no PowerShell path now")

    def test_f6_a_value_formatted_into_the_line(self):
        tree = changed("src/rust/crates/car-platform/src/pwsh.rs", "line.push(script.to_owned());",
                       'line.push(format!("& {{ {script} }}"));')
        self.assertFinding(f6_findings(tree), "pwsh.rs's argv is not one function that hands its script on untouched")

    def test_f6_a_new_pwsh_run_site(self):
        tree = appended("src/rust/crates/car-config/src/lib.rs", "fn go(s: &Starter) { let _ = pwsh::run(s, SCRIPT, &[], T); }")
        self.assertFinding(f6_findings(tree), "pwsh::run is called from car-config")

    def test_an_engine_started_without_being_held(self):
        tree = appended("src/advanced/rust/crates/car-adv-codex/src/autocheck.rs",
                        "pub fn sneak(s: &Spawn) { let _ = SystemStarter.start_listed(s); }")
        self.assertFinding(engine_start_findings(tree), "an engine is started in")

    def test_an_engine_held_for_as_long_as_it_runs(self):
        tree = appended("src/rust/crates/car-codex/src/transport/output.rs",
                        "fn sneak(s: &dyn System, p: &Spawn) { let _held = pairing::held::hold_engine(s, \"\", false); run_to_end(p, 9.0); }")
        self.assertFinding(engine_start_findings(tree), "an engine is held in")

    def test_f13_an_interpreter_crate_in_a_manifest(self):
        tree = changed("src/rust/crates/car-bin/Cargo.toml", "[dependencies]\n", '[dependencies]\npyo3 = "0.22"\n')
        self.assertFinding(f13_findings(tree), "car-bin has a normal dependency on pyo3")

    def test_f13_an_interpreter_crate_in_the_lock(self):
        tree = appended("src/rust/Cargo.lock", '[[package]]\nname = "rustpython-vm"\nversion = "0.4.0"\n')
        self.assertFinding(f13_findings(tree), "locks rustpython-vm")

    def test_f13_the_stand_in_starting_without_a_plan(self):
        tree = appended("src/rust/crates/car-legacy/src/lib.rs",
                        "pub fn sneak(p: &Path) { let s = Spawn::new([p.to_string_lossy().into_owned()]); SystemStarter.start_listed(&s); }")
        self.assertFinding(f13_findings(tree), "car-legacy starts a process in")

    def test_f13_an_interpreter_named_where_nobody_listed_it(self):
        tree = appended("src/rust/crates/car-config/src/lib.rs", 'const PY: &str = "pythonw.exe";')
        self.assertFinding(f13_findings(tree), "car-config lib.rs")

    def test_i15_the_scanner_losing_its_examples(self):
        tree = changed("src/rust/crates/car-platform/tests/golden.rs", '["src", "examples"]', '["src"]')
        self.assertFinding(i15_findings(tree), '"examples"')

    def test_i15_an_edge_nobody_decided_in_the_groundwork_table(self):
        tree = changed("src/rust/tools/check_groundwork.py", '"car-bin": {"car-config",', '"car-bin": {"car-codex", "car-config",')
        self.assertFinding(i15_findings(tree), "STANDARD edges differ")

    def test_i15_the_release_run_not_saying_the_sizes(self):
        tree = changed(".github/workflows/release.yml", "--weigh", "--no-weigh")
        self.assertFinding(i15_findings(tree), "--weigh")

    def test_i15_a_new_file_over_700_lines(self):
        planted = "src/rust/crates/car-config/src/planted_long.rs"
        tree = Tree(ROOT, {planted: "// planted\n" * (LONG_LINES + 1)}, base=TREE)
        self.assertFinding(i15_findings(tree), planted, "701 lines", "not on " + LONG_FILES)
        at_the_line = Tree(ROOT, {planted: "// planted\n" * LONG_LINES}, base=TREE)
        self.assertEqual(long_file_findings(at_the_line)[0], [])

    def test_i15_a_listed_file_grown_past_its_pin(self):
        rel, pin = sorted(json.loads(TREE.read(LONG_FILES)).items())[0]
        tree = appended(rel, "// grown")
        self.assertFinding(i15_findings(tree), rel, "past its pin of %d" % pin)

    def test_i15_a_listed_file_that_shrank_passes_and_is_told_to_lower_its_pin(self):
        rel, pin = sorted(json.loads(TREE.read(LONG_FILES)).items())[0]
        text = TREE.read(rel)
        tree = Tree(ROOT, {rel: text[:text.rindex("\n", 0, len(text) - 1) + 1]}, base=TREE)
        found, notes = long_file_findings(tree)
        self.assertEqual(found, [])
        self.assertIn("%s shrank to %d lines: lower its pin" % (rel, pin - 1), "; ".join(notes))


if __name__ == "__main__":
    unittest.main()
