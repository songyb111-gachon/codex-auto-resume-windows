"""Every thread the Rust product starts that can hold a parsed document runs on a deep stack (AUDIT-v0628 :195).

car-machine's JSON reader takes what the bundled Python 3.14.10 takes - a document nested nearly 17,000 levels deep - and
reads it with a list of its own; dropping, comparing or copying the value it gives back recurses, about 150 bytes a level,
so such a value aborts a thread of the ordinary 2 MB (where Python's own json.loads had read it and gone on). A thread that
reads files, Codex's lines, a caller's text or a network answer is therefore made by `car_machine::stack` (`spawn_deep`,
`try_spawn_deep`, `run_deep`, 64 MiB reserved, a page committed only when touched).

This scans the product's sources of both workspaces (not car-harness, examples, tests, or a file's `#[cfg(test)] mod`):
every `std::thread::spawn(` and `std::thread::Builder::new()` left is one of the threads named below, each of which moves
bytes or waits and never holds a document. A new thread fails here until it is made deep or named with its reason.
"""
from __future__ import annotations

from collections import Counter
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKSPACES = (ROOT / "src" / "rust" / "crates", ROOT / "src" / "advanced" / "rust" / "crates")
SKIPPED_CRATES = {"car-harness"}
STARTS = re.compile(r"std::thread::spawn\(|std::thread::Builder::new\(\)")

# path (from the repository root) -> (how many ordinary starts it keeps, what each moves or waits for)
ORDINARY = {
    "src/rust/crates/car-machine/src/stack.rs": (4, "the deep stack's own fallbacks: where 64 MiB cannot be had"),
    "src/rust/crates/car-bin/src/launcher.rs": (1, "the MCP launcher's relay: bytes from one stream to another"),
    "src/rust/crates/car-bin/src/handed.rs": (2, "the setup's output readers: lines kept as text; the progress window's "
                                          "writer: lines handed to its standard input (seat setupsmall)"),
    "src/rust/crates/car-codex/src/transport/output.rs": (1, "a child's standard output read to its end as bytes"),
    "src/rust/crates/car-platform/src/spawn.rs": (1, "the listed start's `wait_with_output`: the child's standard error "
                                               "read to its end as bytes while its output is read (seat spawnfix2)"),
    "src/rust/crates/car-engine/src/launches.rs": (1, "the empty stand-in thread of a launch whose own thread could not start"),
    "src/rust/crates/car-platform/src/shortcut.rs": (1, "`within`: one shortcut made or read through the shell's COM "
                                                   "interface, an exit number back; no document (beta.2's shortcuts)"),
    "src/rust/crates/car-platform/src/sync.rs": (1, "`held_elsewhere`: the watcher mutex's probe, one wait on a named object off "
                                              "the thread that may own it (seat popfix)"),
    "src/advanced/rust/crates/car-adv/src/autocheck.rs": (1, "the check child's standard output read as bytes"),
    "src/advanced/rust/crates/car-adv/src/courier/api.rs": (1, "the connection's deadline: a timer that shuts the socket"),
    "src/advanced/rust/crates/car-adv/src/engine/anchor.rs": (1, "a timed-out child waited for and its pipes closed"),
    "src/advanced/rust/crates/car-adv/src/engine/updatecheck.rs": (2, "a child's pipes read as bytes; a late child waited for"),
    "src/advanced/rust/crates/car-adv/src/report/github.rs": (1, "`drained`: gh's standard output or error read to its end as "
                                                          "bytes (portfixa a2 writes the input on the calling thread)"),
    "src/advanced/rust/crates/car-adv-bin/src/hook_launcher.rs": (2, "the hook launcher's relays (one start, relay_thread) "
                                                               "and its input's writer: bytes"),
}


def product_part(text: str) -> str:
    """The file up to its `#[cfg(test)] mod ...` (a test module is the file's last item)."""
    lines = text.splitlines()
    for index, line in enumerate(lines):
        if line.strip() == "#[cfg(test)]":
            following = next((each.strip() for each in lines[index + 1:] if each.strip()), "")
            if following.startswith(("mod ", "pub mod ", "pub(crate) mod ")):
                return "\n".join(lines[:index])
    return text


def starts() -> Counter:
    found = Counter()
    for workspace in WORKSPACES:
        for crate in sorted(workspace.iterdir()):
            if crate.name in SKIPPED_CRATES or not (crate / "src").is_dir():
                continue
            for source in sorted((crate / "src").rglob("*.rs")):
                code = "\n".join(line.split("//", 1)[0] for line in product_part(
                    source.read_text(encoding="utf-8")).splitlines())
                count = len(STARTS.findall(code))
                if count:
                    found[source.relative_to(ROOT).as_posix()] = count
    return found


class DeepThreadsTests(unittest.TestCase):
    def test_every_thread_that_can_hold_a_document_is_deep(self):
        found = starts()
        unnamed = {path: count for path, count in found.items() if path not in ORDINARY}
        self.assertEqual(unnamed, {}, "a thread made with std's ordinary stack: make it with car_machine::stack, or name "
                                      "it in ORDINARY with what it moves (it must never hold a parsed document)")
        for path, (count, why) in ORDINARY.items():
            with self.subTest(path=path):
                self.assertEqual(found.get(path, 0), count, "%s keeps %d ordinary thread(s): %s" % (path, count, why))

    def test_the_scan_sees_a_thread(self):
        self.assertEqual(len(STARTS.findall("let t = std::thread::spawn(move || {});")), 1)
        self.assertEqual(product_part("a\n#[cfg(test)]\nmod tests {\nstd::thread::spawn(\n}"), "a")
        self.assertIn("std::thread", product_part("#[cfg(test)]\nfn x() {}\nstd::thread::spawn(|| {});"))


if __name__ == "__main__":
    unittest.main()
