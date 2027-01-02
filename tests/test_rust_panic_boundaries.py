"""Every place a panic could leave the Rust product's code is caught.

Panics are caught at every thread and DLL boundary; abort is reconsidered
in v0.6.28. This checks that each boundary keeps its catch, on the
shipped sources of both workspaces (`src/rust/crates/*/src`, `src/advanced/rust/crates/*/src`; not car-harness, which never
ships, nor tests, examples, a file's `#[cfg(test)]` items or the file a `#[cfg(test)] mod x;` names), read through tests/rustscan.py. Nothing is built or run.

A boundary is one of:
* a thread start: `thread::spawn(`, `thread::Builder ... .spawn(`, car-machine's `spawn_deep(` and `try_spawn_deep(`;
* an `extern "C"` / `extern "system"` function definition: the six DLL exports of `export_core!` (abi.rs, the GUI
  bridge entry `car_bridge` among them), Windows' callbacks (console Ctrl+C, power, EnumWindows), sqlite's authorizer;
* a program's `fn main` (`src/main.rs`, `src/bin/*.rs`): the core, the setup, the link, the legacy stand-ins, the MCP
  launcher and the advanced edition's Stop-hook launcher among them.

Its body is caught when the first statement that does work (after `std::panic::set_hook(..)`, a `let` that only copies
what the body was handed, and the calls in PRELUDE) calls one of CATCHERS (`car_machine::caught::catch`,
`std::panic::catch_unwind`, car-watcher's `fail::guarded` / `fail::quietly`, abi.rs's and the launchers' `guarded`), or
hands the whole body to one function (`std::process::exit(car_bin::setup_main(..))`, `move || pumped(..)`) whose own body
is caught by the same rule. A function named like a catcher is itself held to catching (`test_every_catcher_catches`).
What the rule cannot see is in a table with its reason: ANSWERED (a thread handed a body built elsewhere - the table
names where that body's catch is, and it is checked there - or one whose panic its join answers), RESIDUAL (a body whose
catch is not its first statement, by the plan's decision), NOT_CATCHERS (a function named like a catcher that is
something else). SPANS holds the catches inside a loop the plan named (the tick, each other home's tick and watch, the
exports' shared `answer`, the watcher thread's launcher).

A new boundary without a catch fails here with its file:line; a table entry that no longer matches fails as loudly
(a table can only shrink). `ShownToFail` plants one file in memory (`Tree(overrides=...)`) and wants each rule to fail on
it and pass on its caught twin, as test_rust_structure's planted tests do.
"""
from __future__ import annotations

from pathlib import Path
import re
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)        # rustscan lives next to this file

from rustscan import ROOT, ScanError, Tree  # noqa: E402

TREE = Tree(ROOT)
SKIPPED_CRATES = {"car-harness"}      # `publish = false`, the dev-only differential harness: never shipped
CATCHERS = {"catch", "catch_unwind", "guarded", "quietly"}
THREAD_STARTS = {"spawn_deep", "try_spawn_deep"}
# A free function named like a catcher that is something else; its calls do not count as a catch in its own file.
NOT_CATCHERS = {
    ("src/advanced/rust/crates/car-adv/src/engine/usagestop/start.rs", "guarded"): "`body(gate)` inside core's usage guard: no catch",
}
# What a body may do before its catch: nothing that can panic in a way a person would see.
HARMLESS_LET_CALLS = {"to_owned", "to_vec", "clone", "to_string", "args_os", "skip", "collect", "try_clone", "ok"}
HARMLESS_NEW = {"Vec", "String"}            # `Vec::new()`, `String::new()`: nothing to fail
KEYWORDS = {"let", "if", "match", "while", "for", "return", "in", "loop", "else", "move", "unsafe", "as", "mut", "ref"}
PRELUDE = {
    "set_hook": "the default hook silenced, so a caught panic prints no 'panicked at' text",
    "install_windows_languages": "the advanced main stores a function pointer in a poison-tolerant cell (product/mod.rs)",
}
# A call whose only argument is the work itself: the body is that argument.
WRAPPERS = {"exit", "AssertUnwindSafe", "Some", "Ok"}

# The thread starts the rule cannot read, or whose panic something else answers: (file from the root, the function that
# starts the thread) -> (how many starts there, where the body's catch is, why). "where": (file, function) whose body
# must call a catcher (a body built there and handed in), or None when the reason says why none is needed.
ANSWERED = {
    ("src/rust/crates/car-machine/src/stack.rs", "run_deep"): (
        1, None, "re-raises the body's panic on the caller by design; car_bridge's guard and main_for's catch rely on it"),
    ("src/rust/crates/car-machine/src/stack.rs", "spawn_deep"): (
        2, None, "the deep stack itself: it runs the body its caller hands it, and each caller is held here"),
    ("src/rust/crates/car-machine/src/stack.rs", "try_spawn_deep"): (
        2, None, "the deep stack itself: it runs the body its caller hands it, and each caller is held here"),
    ("src/rust/crates/car-platform/src/spawn.rs", "Child::wait_with_output"): (
        1, None, "the standard-error reader; its join maps a panic to an io::Error the caller gets"),
    ("src/rust/crates/car-platform/src/sync.rs", "held_elsewhere"): (
        1, None, "one wait on a named mutex; its join's panic is read as 'held elsewhere'"),
    ("src/advanced/rust/crates/car-adv/src/engine/anchor.rs", "thread_begin"): (
        1, ("src/advanced/rust/crates/car-adv/src/engine/anchor.rs", "WindowAnchor::finish"),
        "the anchor's waiting thread runs `finish`, whose request wait is caught (D15-PANIC-PLAN 3.2)"),
    ("src/advanced/rust/crates/car-adv/src/engine/updatecheck.rs", "thread_start"): (
        1, ("src/advanced/rust/crates/car-adv/src/engine/updatecheck.rs", "IdleUpdateCheck::check"),
        "the update check's thread runs `check`, whose span is caught so `running` is always cleared (3.2)"),
    ("src/advanced/rust/crates/car-adv/src/engine/wake.rs", "thread_start"): (
        1, ("src/advanced/rust/crates/car-adv/src/engine/wake.rs", "WakeForReset::watch"),
        "the wake timer's target is built in `watch`, its loop caught so `watching` is let go (3.2)"),
    ("src/advanced/rust/crates/car-adv/src/engine/cloud.rs", "started"): (
        1, ("src/advanced/rust/crates/car-adv/src/engine/cloud.rs", "Inner::begin"),
        "its two bodies are built in `begin` and `send`: the steps are caught where they are built, the send in `deliver`, "
        "and either's flag comes down with its thread (`Busy`)"),
    ("src/advanced/rust/crates/car-adv/src/engine/fleet.rs", "thread_spawn"): (
        1, None, "a pass that ends early is seen through the worker's `is_finished` and started again (3.2's 'recovers')"),
    ("src/advanced/rust/crates/car-adv-control/src/control/fleet.rs", "spawn_access"): (
        1, None, "the access's sender is dropped by a panic, and the caller's recv_timeout reads that as no answer"),
    ("src/advanced/rust/crates/car-adv-control/src/report/flow.rs", "Flow::start"): (
        1, ("src/advanced/rust/crates/car-adv-control/src/report/flow.rs", "Flow::start"),
        "the report job's body is built in `start`; its work runs inside catch_unwind and a panic trips the capability"),
}

# (file, function) -> why its catch is not its first statement. The catch must still be in it.
RESIDUAL = {
    ("src/rust/crates/car-host/src/abi/calls.rs", "answer"): (
        "D15's accepted residual: the null `out_len` check before the guard and `hand_out` after it can only fail on "
        "an allocation failure, which aborts anyway (abi.rs's D15 bullet; D15-PANIC-PLAN 2.1 and 7.2)"),
}

# (file, function, the call that must sit inside a catcher's argument): the catches inside a loop the plan named.
SPANS = (
    ("src/rust/crates/car-watcher/src/watchloop.rs", "run_loop", "tick_body"),
    ("src/rust/crates/car-watcher/src/homes.rs", "Homes::tick", "tick"),
    ("src/rust/crates/car-watcher/src/homes.rs", "Homes::watch", "watch"),
    ("src/rust/crates/car-host/src/abi/calls.rs", "answer", "work"),
    ("src/rust/crates/car-watcher/src/launcher.rs", "guarded", "main"),
)

_SITES = re.compile(r"spawn|extern\s+\"|fn\s+main")


def crate_name(rel: str) -> str:
    return rel.split("/crates/", 1)[1].split("/", 1)[0]


def is_entry(rel: str) -> bool:
    tail = rel.split("/src/", 1)[1]
    return tail == "main.rs" or (tail.startswith("bin/") and tail.count("/") == 1)


class Scan:
    """One tree's boundaries and the rules over them."""

    def __init__(self, tree: Tree):
        self.tree = tree
        self.files = {}           # rel -> Source, every shipped file of both workspaces (car-harness left out)
        for workspace in ("standard", "advanced"):
            for crate, folder in tree.crates(workspace).items():
                if crate in SKIPPED_CRATES:
                    continue
                tests = tree.test_files(folder)
                for rel in tree.product_files(folder):
                    if rel not in tests:
                        self.files[rel] = None
        self.crate_files = {}
        for rel in self.files:
            self.crate_files.setdefault(crate_name(rel), []).append(rel)

    def source(self, rel):
        if self.files.get(rel) is None:
            self.files[rel] = self.tree.source(rel)
        return self.files[rel]

    # --- the sites --------------------------------------------------------------------------------------------------

    def sites(self):
        """(kind, rel, line, qualified fn, body) of every boundary; body = (first, last) token indices of what runs,
        or ("forwarded", None) where the thread is handed a value, not a closure."""
        out = []
        for rel in sorted(self.files):
            if not _SITES.search(self.tree.read(rel)):
                continue
            src = self.source(rel)
            tk = src.tokens
            for i, t in enumerate(tk):
                if t.kind != "id" or i + 1 >= len(tk):
                    continue
                if t.text in THREAD_STARTS | {"spawn"} and tk[i + 1].text == "(" and tk[i - 1].text != "fn":
                    if t.text == "spawn" and not self._is_thread_spawn(src, i):
                        continue
                    args = src.argument_tokens(i + 1)
                    out.append(("thread", rel, t.line, src.qualified(i), self._closure_body(src, i + 1, len(args))))
                elif t.text == "fn" and tk[i + 1].kind == "id":
                    fn = next((f for f in src.fns if f.start == i), None)
                    if fn is None:
                        continue
                    extern = i >= 2 and tk[i - 1].kind == "str" and tk[i - 2].text == "extern"
                    if extern:
                        out.append(("extern", rel, t.line, fn.name, (fn.body_start + 1, fn.body_end - 1)))
                    elif fn.name == "main" and not fn.owner and is_entry(rel) and src.holder[i] < 0:
                        out.append(("main", rel, t.line, "main", (fn.body_start + 1, fn.body_end - 1)))
        return out

    @staticmethod
    def _is_thread_spawn(src, i):
        tk = src.tokens
        if tk[i - 1].text == ":" and i >= 3 and tk[i - 3].text == "thread":
            return True                                  # thread::spawn( / std::thread::spawn(
        if tk[i - 1].text != ".":
            return False
        k = i - 1                                        # Builder::new()...spawn(: the chain names thread::Builder
        while k > 0 and tk[k].text not in (";", "{", "}"):
            if tk[k].text == "Builder" and tk[k - 1].text == ":" and k >= 3 and tk[k - 3].text == "thread":
                return True
            k = src.pairs[k] - 1 if tk[k].text in (")", "]") else k - 1
        return False

    def _closure_body(self, src, open_at, count):
        """The token range of the last argument's closure body, or ("forwarded", None)."""
        tk = src.tokens
        close = src.pairs[open_at]
        depth, start = 0, open_at + 1
        for k in range(open_at + 1, close):          # the last top-level argument starts after the last top-level comma
            if tk[k].text in "([{":
                depth += 1
            elif tk[k].text in ")]}":
                depth -= 1
            elif tk[k].text == "," and depth == 0:
                start = k + 1
        k = start
        if tk[k].text == "move":
            k += 1
        if tk[k].text != "|":
            return ("forwarded", None)
        k += 1
        while tk[k].text != "|":                     # the parameters (none for `||`)
            k += 1
        k += 1
        if tk[k].text == "{" and src.pairs[k] == close - 1:
            return (k + 1, close - 2)
        return (k, close - 1)

    # --- statements -------------------------------------------------------------------------------------------------

    @staticmethod
    def statements(src, first, last):
        """The top-level statements of tokens first..last, as (start, end) index pairs."""
        tk, out, start, k = src.tokens, [], first, first
        while k <= last:
            text = tk[k].text
            if tk[k].kind == "punct" and text in "([{":
                closing = src.pairs[k]
                if text == "{" and closing + 1 <= last and tk[closing + 1].text not in (
                        ".", "else", "?", ")", ",", ";", "=", "}") and not (
                        start < k and tk[k - 1].text in ("=", "(", ",")):
                    out.append((start, closing))
                    start = k = closing + 1
                    continue
                k = closing + 1
                continue
            if tk[k].kind == "punct" and text == ";":
                if start < k:
                    out.append((start, k - 1))
                start = k + 1
            k += 1
        if start <= last:
            out.append((start, last))
        return out

    @staticmethod
    def call_names(src, first, last):
        """(index, name, is_method) of every call `name(` in first..last."""
        tk = src.tokens
        return [(k, tk[k].text, tk[k - 1].text == ".") for k in range(first, last + 1)
                if tk[k].kind == "id" and k + 1 <= last and tk[k + 1].text == "(" and tk[k - 1].text != "fn"
                and tk[k].text not in KEYWORDS]

    def catches(self, src, first, last):
        return any(name in CATCHERS and not method and (src.where, name) not in NOT_CATCHERS
                   for _, name, method in self.call_names(src, first, last))

    def head(self, src, first, last):
        """The first statement that does work, unwrapped of `unsafe { }`; None for an empty body."""
        for start, end in self.statements(src, first, last):
            tk = src.tokens
            calls = self.call_names(src, start, end)
            if calls and calls[0][1] in PRELUDE:
                continue
            plain = all(name in HARMLESS_LET_CALLS or (name == "new" and tk[k - 3].text in HARMLESS_NEW)
                        for k, name, _ in calls)
            indexed = any(tk[k].text == "[" for k in range(start, end + 1))
            if tk[start].text == "let" and plain and not indexed and not self.catches(src, start, end):
                continue
            if tk[start].text == "unsafe" and tk[start + 1].text == "{" and src.pairs[start + 1] == end:
                return self.head(src, start + 2, end - 1)
            return (start, end)
        return None

    # --- the rule ---------------------------------------------------------------------------------------------------

    def caught(self, rel, first, last, depth=0):
        """None when the body first..last of `rel` is caught; else why not."""
        src = self.source(rel)
        head = self.head(src, first, last)
        if head is None:
            return None                                  # an empty body cannot panic
        if self.catches(src, *head):
            return None
        if depth >= 4:
            return "handed on too deep to follow"
        callee = self._handed_to(src, *head)
        if callee is None:
            return "its first statement (line %d) calls no catcher" % src.tokens[head[0]].line
        found = self.resolve(rel, *callee)
        if found is None:
            return "its first statement (line %d) hands the body to %s, which is not found" % (
                src.tokens[head[0]].line, "::".join(callee[0] + [callee[1]]))
        where, fn = found
        why = self.caught(where, fn.body_start + 1, fn.body_end - 1, depth + 1)
        if why is not None and (where, self._qualified(fn)) in RESIDUAL:
            return None if self.catches(self.source(where), fn.body_start + 1, fn.body_end - 1) else why
        return None if why is None else "it hands the body to %s %s, and %s" % (where, fn.name, why)

    @staticmethod
    def _qualified(fn):
        return "%s::%s" % (fn.owner, fn.name) if fn.owner else fn.name

    def _handed_to(self, src, start, end):
        """(path segments, name) of the one call the statement hands the work to: the first call that is not a
        WRAPPER, a path or free call (a method's receiver cannot be read without types), with nothing before it but a
        `let` pattern, a path and the wrappers' brackets (`Some({ a(); b() })` hands nothing to `a`)."""
        tk = src.tokens
        for k, name, method in self.call_names(src, start, end):
            if name in WRAPPERS:
                continue
            if method or any(tk[j].text in ("{", "|", ";", ".") for j in range(start, k)):
                return None
            path, j = [], k - 1
            while j >= 2 and tk[j].text == ":" and tk[j - 1].text == ":" and tk[j - 2].kind in ("id",):
                path.insert(0, tk[j - 2].text)
                j -= 3
            return (path, name)
        return None

    def resolve(self, rel, path, name):
        """The (file, Fn) a call `path::name(` names: a free function (no impl), found in the crate the path names (the
        calling file's own crate for `crate`, `$crate`, `self`, `super` or a module), the calling file first."""
        crate = crate_name(rel)
        if path and path[0] not in ("crate", "$crate", "self", "super") and path[0].replace("_", "-") in self.crate_files:
            crate = path[0].replace("_", "-")
        candidates = [rel] if crate == crate_name(rel) else []
        candidates += [each for each in sorted(self.crate_files.get(crate, [])) if each != rel]
        found = []
        for each in candidates:
            for fn in self.source(each).fns:
                if fn.name == name and not fn.owner:
                    found.append((each, fn))
            if found and each == rel:
                return found[0]
        modules = [segment for segment in path if segment not in ("crate", "$crate", "self", "super")]
        if len(found) > 1 and modules:
            found = [(each, fn) for each, fn in found
                     if Path(each).stem == modules[-1] or Path(each).parent.name == modules[-1]] or found
        if len(found) > 1:
            raise ScanError("%s: %s is defined %d times in %s" % (rel, name, len(found), crate))
        return found[0] if found else None

    def function(self, rel, qualified):
        src = self.source(rel)
        hits = [fn for fn in src.fns if self._qualified(fn) == qualified]
        if len(hits) != 1:
            raise ScanError("%s: %d functions named %s" % (rel, len(hits), qualified))
        return src, hits[0]

    # --- the findings -----------------------------------------------------------------------------------------------

    def uncaught(self):
        """Every boundary that is not caught and not answered by a table: 'file:line kind: why'."""
        findings, forwarded = [], {}
        for kind, rel, line, qualified, body in self.sites():
            if body[0] == "forwarded" or (rel, qualified) in ANSWERED:
                forwarded.setdefault((rel, qualified), []).append(line)
                if (rel, qualified) not in ANSWERED:
                    findings.append("%s:%d thread: handed a body built elsewhere; wrap it in a catcher or name it in "
                                    "ANSWERED with where its catch is" % (rel, line))
                continue
            why = self.caught(rel, *body)
            if why is not None:
                findings.append("%s:%d %s %s: %s" % (rel, line, kind, qualified or "(item)", why))
        for (rel, qualified), (count, where, reason) in ANSWERED.items():
            lines = forwarded.get((rel, qualified), [])
            if len(lines) != count:
                findings.append("ANSWERED %s %s: %d thread start(s) there, the table says %d (%s)" % (
                    rel, qualified, len(lines), count, reason))
            if where is not None:
                src, fn = self.function(*where)
                if not self.catches(src, fn.body_start + 1, fn.body_end - 1):
                    findings.append("ANSWERED %s %s: its body's catch is gone from %s %s (%s)" % (
                        rel, qualified, where[0], where[1], reason))
        for (rel, qualified), reason in RESIDUAL.items():
            src, fn = self.function(rel, qualified)
            if not self.catches(src, fn.body_start + 1, fn.body_end - 1):
                findings.append("RESIDUAL %s %s: no catcher left in it (%s)" % (rel, qualified, reason))
        return findings

    def uncaught_spans(self):
        findings = []
        for rel, qualified, call in SPANS:
            src, fn = self.function(rel, qualified)
            ranges = [(k + 1, src.pairs[k + 1]) for k, name, method in self.call_names(src, fn.body_start, fn.body_end)
                      if name in CATCHERS and not method]
            calls = [k for k, name, _ in self.call_names(src, fn.body_start, fn.body_end) if name == call]
            if not calls:
                findings.append("%s %s: no call of %s any more (SPANS is stale)" % (rel, qualified, call))
            for k in calls:
                if not any(a < k < b for a, b in ranges):
                    findings.append("%s:%d %s: %s runs outside a catcher" % (rel, src.tokens[k].line, qualified, call))
        return findings

    def uncaught_catchers(self):
        """A free function named like a catcher that does not catch."""
        findings = []
        for rel in sorted(self.files):
            if not re.search(r"fn\s+(catch|guarded|quietly)\b", self.tree.read(rel)):
                continue
            src = self.source(rel)
            for fn in src.fns:
                if fn.name in CATCHERS and not fn.owner and (rel, fn.name) not in NOT_CATCHERS:
                    inner = [name for _, name, method in self.call_names(src, fn.body_start + 1, fn.body_end - 1)
                             if not method]
                    if not ({"catch", "catch_unwind"} & set(inner)):
                        findings.append("%s:%d fn %s calls neither catch nor catch_unwind" % (
                            rel, src.tokens[fn.start].line, fn.name))
        for rel, name in NOT_CATCHERS:
            if rel not in self.files or not any(fn.name == name and not fn.owner for fn in self.source(rel).fns):
                findings.append("NOT_CATCHERS %s %s: no such function any more" % (rel, name))
        return findings


SCAN = Scan(TREE)


class PanicBoundaryTests(unittest.TestCase):
    maxDiff = None

    def test_every_boundary_is_caught(self):
        self.assertEqual(SCAN.uncaught(), [], "a boundary a panic can leave by (D15): wrap its body in "
                                              "car_machine::caught::catch (or guarded / quietly in car-watcher)")

    def test_the_named_loops_catch_each_round(self):
        self.assertEqual(SCAN.uncaught_spans(), [])

    def test_every_catcher_catches(self):
        self.assertEqual(SCAN.uncaught_catchers(), [])

    def test_the_scan_found_the_boundaries_it_is_about(self):
        sites = SCAN.sites()
        externs = {name for kind, _, _, name, _ in sites if kind == "extern"}
        self.assertLessEqual({"car_start", "car_stop", "car_bridge", "car_next_event", "car_post_action", "car_free",
                              "interrupted", "told", "each", "authorizer"}, externs)
        mains = {rel for kind, rel, *_ in sites if kind == "main"}
        for rel in ("src/rust/crates/car-bin/src/main.rs", "src/rust/crates/car-bin/src/bin/mcp.rs",
                    "src/rust/crates/car-bin/src/bin/setup.rs", "src/rust/crates/car-bin/src/bin/link.rs",
                    "src/rust/crates/car-legacy/src/bin/pythonw.rs", "src/advanced/rust/crates/car-adv-bin/src/main.rs",
                    "src/advanced/rust/crates/car-adv-bin/src/bin/hook.rs"):
            self.assertIn(rel, mains)
        threads = [s for s in sites if s[0] == "thread"]
        self.assertGreater(len(threads), 40)
        self.assertFalse(any(rel.startswith("src/rust/crates/car-harness/") for _, rel, *_ in sites))


# --- each rule shown to fail ------------------------------------------------------------------------------------------

def planted(rel: str, text: str) -> Scan:
    return Scan(Tree(ROOT, {rel: text}, base=TREE))


def changed(rel: str, old: str, new: str) -> Scan:
    text = TREE.read(rel)
    if old not in text:
        raise AssertionError("%s no longer holds %r" % (rel, old))
    return Scan(Tree(ROOT, {rel: text.replace(old, new, 1)}, base=TREE))


PLANT = "src/rust/crates/car-watcher/src/planted_d15.rs"


class ShownToFail(unittest.TestCase):
    def only(self, findings, rel):
        mine = [each for each in findings if rel in each]
        self.assertEqual(len(mine), 1, findings)
        return mine[0]

    def test_a_new_thread_without_a_catch(self):
        bare = ("pub fn go() {\n    let _ = std::thread::spawn(move || {\n        work();\n    });\n}\n"
                "fn work() { let v = vec![0u8]; let _ = v[1]; }\n")
        self.assertIn(PLANT + ":2 thread go", self.only(planted(PLANT, bare).uncaught(), PLANT))
        caught = bare.replace("work();\n", "let _ = car_machine::caught::catch(work);\n")
        self.assertEqual(planted(PLANT, caught).uncaught(), [])

    def test_a_new_deep_thread_without_a_catch(self):
        bare = ("pub fn go() {\n    let _ = car_machine::stack::try_spawn_deep(\"x\", move || work());\n}\n"
                "fn work() { let v = vec![0u8]; let _ = v[1]; }\n")
        self.assertIn(":2 thread go", self.only(planted(PLANT, bare).uncaught(), PLANT))
        caught = bare.replace("let v = vec![0u8]; let _ = v[1];", "crate::fail::quietly(|| {});")
        self.assertEqual(planted(PLANT, caught).uncaught(), [])

    def test_a_builder_thread_without_a_catch(self):
        bare = ("pub fn go() {\n    let _ = std::thread::Builder::new().name(\"x\".into())\n"
                "        .spawn(move || { work(); });\n}\nfn work() { let v = vec![0u8]; let _ = v[1]; }\n")
        self.assertIn(":3 thread go", self.only(planted(PLANT, bare).uncaught(), PLANT))

    def test_a_thread_handed_a_body_built_elsewhere(self):
        bare = "pub fn go(run: Box<dyn FnOnce() + Send>) {\n    let _ = std::thread::spawn(run);\n}\n"
        self.assertIn("handed a body built elsewhere", self.only(planted(PLANT, bare).uncaught(), PLANT))

    def test_a_windows_callback_without_a_catch(self):
        bare = ("unsafe extern \"system\" fn called(_kind: u32) -> i32 {\n    work();\n    1\n}\n"
                "fn work() { let v = vec![0u8]; let _ = v[1]; }\n")
        self.assertIn(":1 extern called", self.only(planted(PLANT, bare).uncaught(), PLANT))
        caught = bare.replace("    work();\n    1\n", "    car_machine::caught::catch(work);\n    1\n")
        self.assertEqual(planted(PLANT, caught).uncaught(), [])

    def test_the_console_handler_losing_its_catch(self):
        rel = "src/rust/crates/car-platform/src/console.rs"
        SCAN.function(rel, "handled")              # the split-out body Windows' callback hands its work to
        found = changed(rel, "car_machine::caught::catch(body)", "Ok::<(), ()>(body())").uncaught()
        self.assertTrue(any(rel in each and "interrupted" in each for each in found), found)

    def test_an_export_losing_its_guard(self):
        rel = "src/rust/crates/car-host/src/abi/calls.rs"
        found = changed(rel, "    guarded(\"car_stop\", || {", "    Some({").uncaught()
        self.assertTrue(any("abi.rs" in each and "car_stop" in each for each in found), found)

    def test_the_bridge_export_reaching_past_answer(self):
        rel = "src/rust/crates/car-host/src/abi/calls.rs"
        found = changed(rel, "let bytes = guarded(name, || {", "let bytes = Some({").uncaught()
        self.assertTrue(any("RESIDUAL" in each and "answer" in each for each in found), found)
        self.assertTrue(any("car_bridge" in each for each in found), found)

    def test_the_mcp_launcher_main_losing_its_catch(self):
        rel = "src/rust/crates/car-bin/src/bin/mcp.rs"
        found = changed(rel, "car_bin::launcher::guarded(car_bin::launcher::run)", "car_bin::launcher::run()").uncaught()
        self.assertIn(rel + ":", self.only(found, rel))

    def test_the_hook_launcher_main_losing_its_catch(self):
        rel = "src/advanced/rust/crates/car-adv-bin/src/bin/hook.rs"
        found = changed(rel, "std::panic::catch_unwind(hook_launcher::run).unwrap_or(0)", "hook_launcher::run()").uncaught()
        self.assertIn(rel + ":", self.only(found, rel))

    def test_a_main_handing_on_to_an_uncaught_function(self):
        rel = "src/rust/crates/car-bin/src/lib.rs"
        found = changed(rel, "std::panic::catch_unwind(|| car_machine::stack::run_deep(move || setup(&edition, "
                             "&words, own)))\n        .unwrap_or(FAILED)",
                        "car_machine::stack::run_deep(move || setup(&edition, &words, own))").uncaught()
        self.assertTrue(any("bin/setup.rs" in each and "setup_main" in each for each in found), found)

    def test_a_new_program_without_a_catch(self):
        rel = "src/rust/crates/car-bin/src/bin/planted.rs"
        bare = "fn main() {\n    std::process::exit(work());\n}\nfn work() -> i32 { 0 }\n"
        self.assertIn(rel + ":1 main", self.only(planted(rel, bare).uncaught(), rel))
        caught = bare.replace("exit(work())", "exit(std::panic::catch_unwind(work).unwrap_or(1))")
        self.assertEqual(planted(rel, caught).uncaught(), [])

    def test_the_tick_outside_its_catch(self):
        rel = "src/rust/crates/car-watcher/src/watchloop.rs"
        found = changed(rel, "let result = guarded(|| {\n            crate::trip::wire(\"tick\");",
                        "let result = Ok::<_, ()>({\n            crate::trip::wire(\"tick\");").uncaught_spans()
        self.assertIn("tick_body runs outside a catcher", self.only(found, rel))

    def test_a_forwarded_body_losing_its_catch(self):
        rel = "src/advanced/rust/crates/car-adv/src/engine/anchor.rs"
        found = changed(rel, "let answered = car_machine::caught::catch(move || match process {",
                        "let answered = Ok::<_, ()>(match process {").uncaught()
        self.assertIn("catch is gone", self.only(found, rel))

    def test_a_catcher_that_does_not_catch(self):
        bare = "pub fn guarded(body: impl FnOnce() -> i32) -> i32 {\n    body()\n}\n"
        self.assertIn(PLANT + ":1 fn guarded", self.only(planted(PLANT, bare).uncaught_catchers(), PLANT))

    def test_a_table_entry_left_behind(self):
        rel = "src/advanced/rust/crates/car-adv/src/engine/wake.rs"
        found = changed(rel, "pub fn thread_start(", "pub fn thread_started(").uncaught()
        self.assertTrue(any("ANSWERED %s thread_start" % rel in each for each in found), found)

    def test_a_harness_thread_is_not_held(self):
        rel = "src/rust/crates/car-harness/src/planted_d15.rs"
        text = "pub fn go() { std::thread::spawn(|| work()); }\nfn work() { let v = vec![0u8]; let _ = v[1]; }\n"
        self.assertEqual(planted(rel, text).uncaught(), [])

    def test_a_test_only_thread_is_not_held(self):
        text = "#[cfg(test)]\nmod tests {\n    fn go() { std::thread::spawn(|| work()); }\n    fn work() {}\n}\n"
        self.assertEqual(planted(PLANT, text).uncaught(), [])

    def test_a_file_is_test_code_by_its_declaration_and_not_by_its_name(self):
        rel = PLANT[:-len(".rs")] + "/tests.rs"
        bare = "pub fn go() { std::thread::spawn(|| work()); }\nfn work() { let v = vec![0u8]; let _ = v[1]; }\n"

        def found(declared):
            return Scan(Tree(ROOT, {PLANT: declared, rel: bare}, base=TREE)).uncaught()
        for declared in ("#[cfg(test)]\nmod tests;\n", "fn a() {}\n#[cfg(all(test, windows))]\npub(crate) mod tests;\n"):
            with self.subTest(declared=declared):
                self.assertEqual(found(declared), [])
        for declared in ("", "mod tests;\n", "// #[cfg(test)] mod tests;\nmod tests;\n", "#[cfg(not(test))]\nmod tests;\n",
                         "#[cfg(any(test, feature = \"probe\"))]\nmod tests;\n", "#[cfg(test)]\nuse a::b;\nmod tests;\n",
                         "#[cfg(test)]\nmod tests;\n#[cfg(not(test))]\nmod tests;\n"):
            with self.subTest(declared=declared):
                self.only(found(declared), rel)


if __name__ == "__main__":
    unittest.main()
