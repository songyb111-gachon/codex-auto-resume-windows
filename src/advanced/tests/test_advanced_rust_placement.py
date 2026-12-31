"""Hold the Rust split to its module inventory and to the historical Python responsibilities.

rust_placement.txt has one row per source module: item, module, then the sorted modules on
other items it reaches. Review the exact changes on every cut, even if the group edges
are unchanged. Include grouped imports in addition to the original literal path census.
Physical ownership follows extracted libraries independently of the Python stack.

  * a module is placed by the Python module of its path (`state::py` by `state`, `engine::usage` by `engine.usage`,
    the longest that exists), else by `PLACED` - the port's own modules, which have no Python twin (the plug's entry
    points in `product`, the generated tables, the measurement harness's parts). Every module is on exactly one item;
    an entry of PLACED that the Python placement could give, or that names no module, fails.
  * `PORT_EDGES` - the item edges the Rust paths make that the Python imports do not (EDGES), each
    with what makes it. Only shrinks: an entry that is no longer an edge, or that the Python graph has, fails. Every
    other Rust edge is one of the Python graph's.

Nothing is built or imported; the sources are read as text, comments and a file's `#[cfg(test)] mod` left out.
"""
from __future__ import annotations

from collections import defaultdict
from pathlib import Path
import re
import unittest
import sys

_TESTS = str(Path(__file__).resolve().parents[3] / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)
from rustscan import product_text

ROOT = Path(__file__).resolve().parents[3]
CRATES = ROOT / "src" / "advanced" / "rust" / "crates"
INVENTORY = Path(__file__).with_name("rust_placement.txt")


# Published module assignments and edges against which the Rust port is checked.
PACKAGE = "codex_auto_resume_advanced"

def _q(name: str) -> str:
    return PACKAGE if name == "" else PACKAGE + "." + name

MACHINE, PLATFORM, CODEX, COURIER, STORE, ENGINE, HOOK, CONTROL, POLICY = (
    "machine", "platform", "codex", "courier", "store", "engine", "hook", "control", "policy")

RETIRED, TOOLING = "retired", "tooling"

REFERENCE_CRATES = (MACHINE, PLATFORM, CODEX, COURIER, STORE, ENGINE, HOOK, CONTROL, POLICY)

ITEMS = REFERENCE_CRATES + (RETIRED, TOOLING)

ITEM = {_q(name): item for item, names in {
    # Every word the rest of it stores, journals or answers with.
    MACHINE: ("vocabulary",),
    # Windows calls and where a secret goes.
    PLATFORM: ("credentials", "win", "win.appclose", "win.dpapi", "win.stopflag", "win.waketimer"),
    # The App Server methods that live only here, the one-turn session, and what is read of Codex's own files.
    CODEX: ("codex", "codex.account", "codex.authfile", "codex.conversation", "codex.credits", "codex.goals",
            "codex.headless", "codex.inuse", "codex.ipc", "codex.lineage", "codex.protocol", "codex.restart",
            "codex.sessions", "codex.swap", "codex.threads", "codex.tokens", "codex.turns", "codex.wmi_escape",
            "autocheck", "compatdata"),
    # The channel's own process and what it speaks: Telegram, the local page, the outbox.
    COURIER: ("courier", "courier.__main__", "courier.address", "courier.api", "courier.channels", "courier.feed",
              "courier.http", "courier.keep", "courier.launch", "courier.outbox", "courier.page",
              "courier.resident", "courier.telegram"),
    # config/advanced/advanced.sqlite, the claim ledger over both editions' records, the account profiles,
    # the images and the watcher's own log.
    STORE: ("state", "state.account", "state.analytics", "state.arming", "state.chat", "state.choices",
            "state.continuations", "state.journal", "state.meter", "state.opens", "state.prompts", "state.records",
            "state.resets", "state.restarts", "state.runs", "state.schema", "state.session", "state.spend",
            "state.steers", "ledger", "profiles", "images", "watchlog"),
    # What the plug's points ask of it, one module per capability, and the runtime that asks the registry.
    ENGINE: ("", "plug", "runtime", "engine", "engine.account", "engine.admitted", "engine.analytics",
             "engine.anchor", "engine.autoswitch", "engine.capacity", "engine.chat", "engine.compact",
             "engine.continued", "engine.credits", "engine.earlyreset", "engine.emptyreply",
             "engine.everyconversation", "engine.fallback", "engine.feed", "engine.fleet", "engine.foropen",
             "engine.goal", "engine.headless", "engine.hookclaims", "engine.keepgoing", "engine.markerfree",
             "engine.oncemore", "engine.opentarget", "engine.parallel", "engine.powertasks", "engine.promptqueue",
             "engine.push", "engine.remote", "engine.resetmessage", "engine.resetwatch", "engine.retries",
             "engine.sessions", "engine.silent", "engine.steer", "engine.subagent", "engine.supervise",
             "engine.updatecheck", "engine.usage", "engine.usagestop", "engine.wake", "engine.wrapwords"),
    # The hook Codex runs, read and answered.
    HOOK: ("hook", "hook.format", "hook.handler"),
    # The Dashboard's bridge commands and a model's MCP tools (P10), the commands behind them, and the
    # compatibility report this PC's records make.
    CONTROL: ("surfaces", "control", "control.account", "control.analytics", "control.autoswitch", "control.chat",
              "control.codexstart", "control.conversations", "control.courier", "control.earlycheck",
              "control.fleet", "control.follow", "control.hookplugin", "control.keepgoing", "control.opencodex",
              "control.powertasks", "control.prompts", "control.remote", "control.resets", "control.sendnow",
              "control.steer", "report", "report.document", "report.flow", "report.github", "report.records"),
    # What a capability is and who turns it on: the registry, the arming, the statements, the standards a
    # capability may depart from, what an administrator's keys allow, and the build-time table of measurements.
    POLICY: ("registry", "arming", "policy", "standards", "statement", "measured"),
    # No Python picker in the Rust edition.
    RETIRED: ("control.pythons", "courier.pythonorg", "pythoncheck"),
    # run from a checkout by a person.
    TOOLING: ("measure", "evidence"),
}.items() for name in names}

EDGES = {
    (CODEX, CONTROL), (CODEX, MACHINE), (CODEX, PLATFORM), (CODEX, POLICY), (CODEX, STORE),
    (CONTROL, CODEX), (CONTROL, COURIER), (CONTROL, ENGINE), (CONTROL, HOOK), (CONTROL, MACHINE),
    (CONTROL, PLATFORM), (CONTROL, POLICY), (CONTROL, RETIRED), (CONTROL, STORE),
    (COURIER, CODEX), (COURIER, CONTROL), (COURIER, ENGINE), (COURIER, MACHINE), (COURIER, PLATFORM),
    (COURIER, POLICY),
    (ENGINE, CODEX), (ENGINE, CONTROL), (ENGINE, COURIER), (ENGINE, MACHINE), (ENGINE, PLATFORM),
    (ENGINE, POLICY), (ENGINE, RETIRED), (ENGINE, STORE), (ENGINE, TOOLING),
    (HOOK, ENGINE), (HOOK, MACHINE), (HOOK, POLICY), (HOOK, STORE),
    (POLICY, CODEX), (POLICY, CONTROL), (POLICY, COURIER), (POLICY, ENGINE), (POLICY, MACHINE),
    (POLICY, RETIRED), (POLICY, STORE),
    (RETIRED, COURIER), (RETIRED, MACHINE),
    (STORE, CODEX), (STORE, CONTROL), (STORE, COURIER), (STORE, ENGINE), (STORE, MACHINE), (STORE, PLATFORM),
    (STORE, POLICY),
    (TOOLING, CODEX), (TOOLING, CONTROL), (TOOLING, ENGINE), (TOOLING, MACHINE), (TOOLING, POLICY),
    (TOOLING, STORE),
}

# The port's own modules: no Python module of their path.
PLACED = {
    "cloud": POLICY, "cloud_failure": POLICY, "cloud_time": POLICY,
    "cloud_time::tests": POLICY, "cloud_course": POLICY, "cloud_course::tests": POLICY,
    # the capability's code, its make table and the two codes the table names (plug.py's hooks and registry's makes)
    "capabilities": ENGINE, "capabilities::report": ENGINE, "capabilities::stophook": ENGINE,
    "capabilities::codexstart": ENGINE, "capabilities::sendnow": ENGINE, "capabilities::opencodex": ENGINE,
    # the runtime as the control layer's cards borrow it (control::context)
    "capabilities::live": ENGINE,
    # arming.py's own: the compatibility views it asks for and the seams it reaches the rest through
    "compat_views": POLICY, "seam": POLICY, "assessment": POLICY,
    # the foundations: Python's JSON and time, and the shared borrow guard
    "raised": MACHINE, "contracts": MACHINE, "turn": MACHINE, "jsonx": MACHINE, "kept": MACHINE, "pytime": MACHINE,
    # tables generated from the tag at build time, beside the module each feeds
    "vocabulary_gen": MACHINE, "measured_gen": POLICY, "registry_gen": POLICY, "standards_gen": POLICY,
    "statement_gen": POLICY,
    # measure.py's probes, split by the port into files of their own
    "measure_accounts": TOOLING, "measure_held": TOOLING, "measure_history": TOOLING, "measure_looks": TOOLING,
    "measure_scratch": TOOLING, "measure_stage4": TOOLING, "measure_usage": TOOLING,
    # measure_history.rs's line and token readers, a child of it (`#[path] mod tokens`)
    "measure_history_tokens": TOOLING,
    # what a measurement fails with, a child of measure.rs, and its tests
    "measure_fault": TOOLING, "measure_fault_tests": TOOLING,
    # evidence.rs's prerequisite rows, a test-only file of its own (`#[cfg(test)] #[path] mod o3_rows`) -
    # beside evidence, on the item the Python placement gives evidence.py
    "evidence_o3": TOOLING,
    # evidence_o3's rows of measure_accounts and measure_held, test-only children of it
    # (`#[path] mod`) that bring evidence_o3.rs under its pin - beside it, on its item
    "evidence_o3_accounts": TOOLING, "evidence_o3_held": TOOLING,
    # measure.rs's m2b-try tests, moved unchanged to a test-only file of its own (`#[cfg(test)] #[path] mod`) -
    # beside measure, on the item the Python placement gives measure.py
    "measure_try_tests": TOOLING,
    # m2b-try's release tests, a test-only child of measure_try_tests
    # (`#[cfg(test)]`, `#[path] mod goalback`) that keeps that file under I15's 700 lines - beside it, on its item
    "measure_try_goalback_tests": TOOLING,
    # measure.rs's M2b regression tests, moved unchanged to a test-only file
    # of their own (`#[cfg(test)] #[path] mod audit_m2b_tests`, `#![cfg(test)]`) as the m2b-try tests were
    "measure_audit_m2b_tests": TOOLING,
    # Use the policy proof model directly, without the engine's live evidence store.
    "arming_nu9_tests": POLICY, "compatdata_nu7_tests": CODEX,
    # Arming regression tests live beside arming.rs in their own file.
    "arming_nur_tests": POLICY, "arming_words_tests": POLICY,
    "registry_beta_tests": POLICY,
    # 9c266e8f0: arming.rs's reads of engine::localproof for a surface (Diagnostics'
    # local_proof rows), a child of it (`#[path] mod localproof_view`) - beside arming, on the item the Python
    # placement gives arming.py
    "arming_localproof": POLICY, "arming_owed": POLICY,
    # arming.rs's operations for the callers that take an answer alone
    "arming_raising": POLICY,
    # the keys of arming's answers, which the registry's own words lend
    "arming_keys": POLICY, "arming_keys_tests": POLICY,
    "proof": POLICY, "proof_view": POLICY, "try_result": POLICY,
    # eec9034c9: the MQR probe (`measure::route`), measure.rs's probe split out like the other measure_*
    # files; it asks the vocabulary, the policy's registry and the autocheck's schema judging, and writes evidence's file
    "measure_route": TOOLING,
    # measure_route.rs's refused adds, a child of it (`#[path] mod refusals`)
    "measure_route_refusals": TOOLING,
    # MQR's one send through Engine::dispatch_measurement, a child of it (`#[path] mod send`)
    "measure_route_send": TOOLING,
    # The installed edition's entry points: edition.load, the plug's options and edges, each role's live world
    "product::account_runner": ENGINE, "product::courier_runtime": ENGINE, "product": ENGINE,
    "product::edges": ENGINE, "product::world": ENGINE, "product::worlds": ENGINE,
    # b8b766f35: product's source-tree tests, a test-only file of their own (`#[cfg(test)] #[path] mod
    # source_tree_tests`) that keeps product/mod.rs under its pin - beside product, on its item
    "product::source_tree_tests": ENGINE,
    "product::courier": COURIER, "product::hook": HOOK, "product::surfaces": CONTROL, "product::measuring": TOOLING,
    # product::measuring's MSWAP hand, a child of it
    "product::measuring::mswap": TOOLING,
    # The soak's look at what the runtime and its codes hold (feature `soak-probe`, never in a shipped
    # build), asked by the plug - beside the runtime it reads
    "memprobe": ENGINE,
}

# Item edges the Rust paths make that the Python imports do not: (from, to) -> what makes it.
PORT_EDGES = {
    (COURIER, STORE): "the courier's modules (api, channels, feed, keep, launch, main, outbox, resident, telegram) open "
                      "their rows through state's session, sql and py helpers; the Python courier imports no state module",
    (COURIER, HOOK): "product::courier (the courier role's live world) reads product::hook's live hands",
    (CONTROL, TOOLING): "surfaces and product::surfaces run the card's measurement (measure, product::measuring) "
                        "themselves; in the Python only the engine's runtime imports measure",
    (HOOK, PLATFORM): "product::hook (the Stop hook's live hands) reads credentials' Credential Manager",
    (PLATFORM, MACHINE): "credentials borrow membership and implement the shared token contract",
    (TOOLING, HOOK): "product::measuring's Stop-hook hand writes hook::format's line (M4's note)",
}

CRATE_PATH = re.compile(r"\bcrate::((?:[a-z_][a-z0-9_]*::)*[a-z_][a-z0-9_]*)")
SUPER_PATH = re.compile(r"(?<![A-Za-z0-9_:])((?:super::)+)((?:[a-z_][a-z0-9_]*::)*[a-z_][a-z0-9_]*)")


# Only extracted responsibilities move. Live composition stays with the engine.
EXTRACTED = {
    MACHINE: "car-adv-machine", PLATFORM: "car-adv-platform", POLICY: "car-adv-policy",
    STORE: "car-adv-store", CODEX: "car-adv-codex", HOOK: "car-adv-hook",
    COURIER: "car-adv-courier", CONTROL: "car-adv-control",
}
COMPOSITION = {"product::courier", "product::hook", "product::surfaces"}


def roots():
    expected = {"car-adv", *EXTRACTED.values()}
    # The programs, and the edition's window: it stands beside the engine, not in its split (its own test below).
    actual = {f.parent.name for f in CRATES.glob("*/Cargo.toml")} - {"car-adv-bin", "car-adv-host", "car-adv-window"}
    if actual != expected:
        raise AssertionError(f"stale source roots: extra {actual - expected}, missing {expected - actual}")
    return {name: CRATES / name / "src" for name in sorted(expected)}


def modules() -> dict:
    """Unique physical files, including generated and separate test modules."""
    found = {}
    for name, root in roots().items():
        if not (root / "lib.rs").is_file():
            raise AssertionError(f"missing library root: {name}")
        for path in sorted(root.rglob("*.rs")):
            parts = list(path.relative_to(root).with_suffix("").parts)
            if parts == ["lib"]:
                continue
            if parts[-1] == "mod":
                parts.pop()
            module = "::".join(parts)
            if module in found:
                raise AssertionError(f"duplicate owner of {module}: {found[module]} and {path}")
            found[module] = path
    return found


def code(path: Path) -> str:
    """The file's code, with test-only items and line comments out."""
    text = product_text(path.read_text(encoding="utf-8"))
    return "\n".join(line.split("//", 1)[0] for line in text.splitlines())


def python_item(module: str):
    dotted = module.replace("::", ".")
    while dotted:
        item = ITEM.get(_q(dotted))
        if item is not None:
            return item
        dotted = dotted.rpartition(".")[0]
    return None


def item_of(module: str):
    return PLACED.get(module) or python_item(module)


def _resolve(path: str, known: set):
    while path and path not in known:
        path = path.rpartition("::")[0]
    return path or None


def expand(tree, prefix=""):
    """Expand a Rust use tree, including nested groups, self, and renamed imports."""
    head, brace, group = tree.strip().partition("{")
    if not brace:
        leaf = head.split(" as ", 1)[0].strip()
        yield prefix.rstrip(":") if leaf == "self" else prefix + leaf
        return
    depth = start = 0
    for i, char in enumerate(group):
        if depth == 0 and char in ",}":
            if group[start:i].strip():
                yield from expand(group[start:i], prefix + head.strip())
            start = i + 1
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1


def paths(text):
    for tree in re.findall(r"\buse\s+([^;]+);", text):
        if "{" in tree:
            text += "\n" + "\n".join(expand(tree))
    for crate in EXTRACTED.values():
        text = text.replace(crate.replace("-", "_") + "::", "crate::")
    return text


def edges() -> dict:
    """{(from item, to item): the module pairs that make it} over every `crate::` and `super::` path."""
    found_modules = modules()
    known = set(found_modules)
    found = defaultdict(set)
    for module, path in found_modules.items():
        text = paths(code(path))
        targets = {_resolve(each, known) for each in CRATE_PATH.findall(text)}
        own = module.split("::") if path.name == "mod.rs" else module.split("::")[:-1]
        for supers, rest in SUPER_PATH.findall(text):
            up = supers.count("super::") - 1
            base = own[:len(own) - up] if up <= len(own) else []
            targets.add(_resolve("::".join(base + [rest]), known))
        here = item_of(module)
        for target in targets - {None}:
            there = item_of(target)
            if there != here:
                found[(here, there)].add(module + " -> " + target)
    return found


class PlacementTests(unittest.TestCase):
    def test_window_is_separate_from_the_engine_and_its_split(self):
        import tomllib
        window = CRATES / "car-adv-window"
        manifest = tomllib.loads((window / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(set(manifest["dependencies"]), {
            "car-window", "car-ui", "car-surface", "car-brand", "car-machine", "car-platform", "car-words"})
        for source in (window / "src").rglob("*.rs"):
            with self.subTest(source=source):
                self.assertNotRegex(code(source), r"\b(?:car_adv(?!_window::)(?:_\w+)?|windows)::")

    def test_each_module_has_its_reviewed_owner(self):
        folders = roots()
        for module, path in modules().items():
            owner = "car-adv" if module in COMPOSITION else EXTRACTED.get(item_of(module), "car-adv")
            self.assertTrue(path.is_relative_to(folders[owner]), f"{module} belongs in {owner}: {path}")

    def test_inventory_and_cross_item_paths(self):
        current = {m: [] for m in modules()}
        for pairs in edges().values():
            for pair in pairs:
                source, target = pair.split(" -> ")
                current[source].append(target)
        rows = [" ".join([item_of(m), m, *sorted(current[m])]) for m in sorted(current)]
        self.assertEqual(rows, INVENTORY.read_text(encoding="utf-8").splitlines())

    def test_every_module_is_on_one_item(self):
        unplaced = sorted(module for module in modules() if item_of(module) not in ITEMS)
        self.assertEqual(unplaced, [], "place each in PLACED (or give it a Python twin's path)")

    def test_placed_names_only_modules_the_python_placement_cannot_give(self):
        known = set(modules())
        self.assertEqual(sorted(set(PLACED) - known), [], "PLACED names a module car-adv no longer has")
        self.assertEqual(sorted(module for module in PLACED if python_item(module) is not None), [],
                         "the Python placement gives these: take them out of PLACED")

    def test_a_module_with_a_python_twin_sits_where_the_twin_does(self):
        for module in modules():
            twin = ITEM.get(_q(module.replace("::", ".")))
            if twin is not None:
                with self.subTest(module=module):
                    self.assertEqual(item_of(module), twin)

    def test_every_rust_edge_is_the_python_graphs_or_a_listed_port_edge(self):
        found = edges()
        new = {edge: sorted(made)[:4] for edge, made in found.items()
               if edge not in EDGES and edge not in PORT_EDGES}
        self.assertEqual(new, {}, "an edge the Python graph does not have: list it in PORT_EDGES with what makes it")

    def test_each_port_edge_is_still_one_and_not_the_python_graphs(self):
        found = edges()
        for edge in PORT_EDGES:
            with self.subTest(edge=edge):
                self.assertIn(edge, found, "no longer an edge: take it out")
                self.assertNotIn(edge, EDGES, "the Python graph has it: take it out")


if __name__ == "__main__":
    unittest.main()
