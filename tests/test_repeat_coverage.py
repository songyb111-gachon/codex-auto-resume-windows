"""What repeats in the app, read from the code, and which action of the fast check repeats it (v0.6.28).

The fast check (tests/repeatcheck) can only find growth in what it repeats, and a list a person keeps forgets. So the code
says what repeats: every timer, thread and piece of thread-pool work of gui/ and advanced/gui/, every entry of the icon's menu, every Dashboard page,
every command of the bridge (both editions'), and every thread the shipped Rust crates start. tests/data/repeat_coverage.json
gives each one an answer:

* an action of tests/repeatcheck/repeatcheck.py (ACTIONS), or several;
* `not yet: stage 2`, `3` or `4` - the stage of the plan that will repeat it (after the actions, where they repeat a part);
* `excluded: <why>` - nothing that repeats in the app.

Red when the code has one the file lacks, when the file has one the code no longer has, when an answer names no action and
is neither of the other two, and when a reason is empty. The gap is printed, so it is always in sight:

    python tests/test_repeat_coverage.py            the totals, and every item not covered yet
    python tests/test_repeat_coverage.py --missing  the items the file lacks, and the stale ones

This module only reads files. An item is named by its kind, its file, the type it is in and its text, never by a line number.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
LIST = ROOT / "tests" / "data" / "repeat_coverage.json"
for _folder in (ROOT / "tests", ROOT / "tests" / "repeatcheck"):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

KINDS = ("timer", "thread", "menu", "page", "bridge", "rust-thread")
# A timer, or a piece of work on another thread. `void SetTimer(` and its like declare one and set none.
CSHARP = re.compile(r"new\s+(?:[\w.]+\.)?Timer\s*[({]|(?<!void )(?<!UIntPtr )\bSetTimer\s*\("
                    r"|new\s+(?:System\.Threading\.)?Thread\s*[({]|\bQueueUserWorkItem\s*\("
                    r"|\bRegisterWaitForSingleObject\s*\(|\bTask\.Run\s*\(|\bTask\.Factory\.StartNew\b")
TYPE = re.compile(r"\b(?:class|struct|interface)\s+(\w+)")
RUST = re.compile(r"\bthread::spawn\s*\(|\bthread::Builder::new\s*\(|\bthread::scope\s*\(|\bscope\.spawn\s*\("
                  r"|\b(?:try_)?spawn_deep\s*\(|\brun_deep\s*\(")
NOT_YET = re.compile(r"not yet: stage [234]$")
EXCLUDED = re.compile(r"excluded: \S.{9,}")


class ScanError(RuntimeError):
    pass


def bare(text: str, rust: bool = False) -> str:
    """The text with its comments and the insides of its strings made blank, every other character where it was."""
    if rust:
        token = (r'//[^\n]*|/\*.*?\*/|b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|\'(?:\\[^\n]{1,8}?|[^\\\'\n])\'')
    else:
        token = r'//[^\n]*|/\*.*?\*/|@"(?:""|[^"])*"|"(?:\\.|[^"\\\n])*"|\'(?:\\[^\n]{1,6}?|[^\\\'\n])\''
    return re.sub(token, lambda found: re.sub(r"[^\n]", " ", found.group()), text, flags=re.S)


def block_end(text: str, start: int) -> int:
    """Just past the brace-delimited block that opens at or after `start`."""
    depth = 0
    for brace in re.compile(r"[{}]").finditer(text, start):
        depth += 1 if brace.group() == "{" else -1
        if depth == 0:
            return brace.end()
    raise ScanError("no block that closes opens after %d" % start)


def inside(code: str, at: int) -> str:
    """The innermost type the position is in."""
    name = ""
    for found in TYPE.finditer(code, 0, at):
        if code.find("{", found.end()) < at and block_end(code, found.end()) > at:
            name = found.group(1)
    return name


def line_at(text: str, at: int) -> str:
    return " ".join(text[text.rfind("\n", 0, at) + 1:(text + "\n").find("\n", at)].split())


class Items:
    """The items found, each name once: the second of one text in one type is " #2"."""

    def __init__(self):
        self.names = []

    def add(self, kind: str, rest: str) -> None:
        name, count = "%s: %s" % (kind, rest), 1
        while name in self.names:
            count += 1
            name = "%s: %s #%d" % (kind, rest, count)
        self.names.append(name)


def csharp(items: Items) -> None:
    for folder in ("gui", "advanced/gui"):
        paths = sorted((ROOT / folder).rglob("*.cs"))
        if not paths:
            raise ScanError("no C# source under " + folder)
        for path in paths:
            text = path.read_text(encoding="utf-8")
            code = bare(text)
            for found in CSHARP.finditer(code):
                kind = "timer" if "Timer" in found.group() else "thread"
                items.add(kind, "%s | %s | %s" % (path.relative_to(ROOT).as_posix(), inside(code, found.start()),
                                                  line_at(text, found.start())))


def menu(items: Items) -> None:
    code = bare((ROOT / "gui" / "TrayMenu.cs").read_text(encoding="utf-8"))
    declared = re.findall(r"\b(Menu\w+)\s*=\s*\d+", re.search(r"const int MenuStatus[^;]*;", code).group())
    start = code.index("List<object> MenuItems(")
    offered = set(re.findall(r"\bitem\((Menu\w+)", code[start:block_end(code, start)]))
    if not offered or offered != set(declared):
        raise ScanError("the icon's menu offers %s and declares %s" % (sorted(offered), sorted(declared)))
    for name in declared:
        items.add("menu", name)


def pages(items: Items) -> None:
    order = re.search(r"string\[\] PageOrder = \{([^}]*)\}", (ROOT / "gui" / "Dashboard.cs").read_text(encoding="utf-8")).group(1)
    found = re.findall(r'"(\w+)"', order)
    # The pages the advanced edition adds (its own and Chat), each named by a constant of its own.
    added = []
    for path in sorted((ROOT / "advanced" / "gui").glob("*.cs")):
        added += re.findall(r'\bconst string \w+PageName = "(\w+)"', path.read_text(encoding="utf-8"))
    for name in dict.fromkeys(found + added):
        items.add("page", name)


def bridge(items: Items) -> None:
    folder = ROOT / "rust" / "crates" / "car-control" / "src"
    text = (folder / "commands.rs").read_text(encoding="utf-8")
    code = bare(text, rust=True)
    found = []
    for name in ("pub fn run(", "fn acting("):
        start = code.index(name)
        end = block_end(code, start)
        # The arms of the one `match command`: at its own depth, which rustfmt writes eight spaces in.
        found += re.findall(r'(?m)^ {8}((?:"[a-z-]+"(?:\s*\|\s*)?)+)\s*(?:if [^=]+)?=>', text[start:end])
    core = [name for arm in found for name in re.findall(r'"([a-z-]+)"', arm)]
    words = (ROOT / "advanced/rust/crates/car-adv/src/vocabulary_gen.rs").read_text(encoding="utf-8")
    added = re.findall(r'\bBridgeCommand::\w+ => "([a-z-]+)"', words)
    if len(core) < 40 or len(added) < 30:
        raise ScanError("%d core and %d advanced bridge commands read: the sources changed shape" % (len(core), len(added)))
    for name in dict.fromkeys(core):
        items.add("bridge", name)
    for name in dict.fromkeys(added):
        items.add("bridge", name + " (advanced)")


def without_tests(code: str) -> str:
    """Rust code with every `#[cfg(test)]` item made blank (a `mod x;` is its file's: see test_files)."""
    at = 0
    while True:
        found = re.compile(r"#\[cfg\((?:test|all\(test[^\]]*)\)\]").search(code, at)
        if found is None:
            return code
        semicolon, brace = code.find(";", found.end()), code.find("{", found.end())
        end = semicolon + 1 if 0 <= semicolon < brace or brace < 0 else block_end(code, found.end())
        code = code[:found.start()] + re.sub(r"[^\n]", " ", code[found.start():end]) + code[end:]
        at = end


def test_files(source: Path, text: str) -> set:
    """The files `#[cfg(test)]` modules of this source are written in."""
    found = set()
    for attributes, name in re.findall(r"#\[cfg\(test\)\]((?:\s*#\[[^\]]*\])*)\s*(?:pub(?:\([^)]*\))?\s+)?mod (\w+);", text):
        named = re.search(r'#\[path = "([^"]+)"\]', attributes)
        if named:
            found.add((source.parent / named.group(1)).resolve())
            continue
        folder = source.parent if source.name in ("mod.rs", "lib.rs", "main.rs") else source.with_suffix("")
        found.update({(folder / (name + ".rs")).resolve(), (folder / name / "mod.rs").resolve()})
    return found


def rust(items: Items) -> None:
    texts, tests = {}, set()
    for folder in ("rust/crates", "advanced/rust/crates"):
        for path in sorted((ROOT / folder).glob("*/src/**/*.rs")):
            # car-harness is the tests' own crate: no shipped program has it.
            if path.relative_to(ROOT / folder).parts[0] == "car-harness":
                continue
            texts[path] = path.read_text(encoding="utf-8")
            if "#[cfg(test)]" in texts[path]:
                tests |= test_files(path, texts[path])
    if len(texts) < 100:
        raise ScanError("only %d Rust sources read" % len(texts))
    for path, text in texts.items():
        if path.resolve() in tests or not RUST.search(text) or re.search(r"(?m)^#!\[cfg\(test\)\]", text):
            continue
        code = without_tests(bare(text, rust=True))
        for found in RUST.finditer(code):
            if re.search(r"\bfn\s+$", code[:found.start()]):
                continue                                                    # its declaration, not a thread
            where = re.findall(r"\bfn\s+(\w+)", code[:found.start()])
            items.add("rust-thread", "%s | %s | %s" % (path.relative_to(ROOT).as_posix(), where[-1] if where else "",
                                                       found.group().rstrip("( ")))


def scan() -> list[str]:
    """Every item the code has, in a stable order."""
    items = Items()
    for read in (csharp, menu, pages, bridge, rust):
        read(items)
    return items.names


def listed() -> dict:
    return json.loads(LIST.read_text(encoding="utf-8"))["items"]


def actions() -> set:
    import repeatcheck
    return set(repeatcheck.ACTIONS)


def problems(code: list[str], answers: dict, known: set) -> list[str]:
    """What is wrong between what the code has and what the file answers."""
    wrong = ["no answer: " + name for name in code if name not in answers]
    wrong += ["stale, the code has no such thing: " + name for name in answers if name not in set(code)]
    for name, answer in answers.items():
        named = answer.split(", ") if isinstance(answer, str) and answer else []
        # An action that repeats a part, and the stage that will repeat the rest: `look, not yet: stage 3`.
        part = named[:-1] if len(named) > 1 and NOT_YET.match(named[-1]) else named
        if part and all(one in known for one in part):
            continue
        if isinstance(answer, str) and (NOT_YET.match(answer) or EXCLUDED.match(answer)):
            continue
        wrong.append("neither an action, nor a stage, nor a reason: %s -> %r" % (name, answer))
    return wrong


def totals(answers: dict) -> dict:
    found = {kind: {"covered": 0, "not yet": 0, "excluded": 0} for kind in KINDS}
    for name, answer in answers.items():
        word = "not yet" if "not yet" in answer else "excluded" if answer.startswith("excluded") else "covered"
        found[name.split(":", 1)[0]][word] += 1
    return found


def table(answers: dict) -> str:
    found = totals(answers)
    rows = ["%-12s %8d %8d %9d" % (kind, *found[kind].values()) for kind in KINDS]
    rows.append("%-12s %8d %8d %9d" % ("all", *(sum(one[word] for one in found.values()) for word in ("covered", "not yet", "excluded"))))
    return "\n".join(["%-12s %8s %8s %9s" % ("", "covered", "not yet", "excluded")] + rows)


class CoverageTests(unittest.TestCase):
    def test_everything_that_repeats_has_an_answer_and_every_answer_is_for_something(self):
        answers = listed()
        wrong = problems(scan(), answers, actions())
        print("\n" + table(answers), file=sys.stderr)
        self.assertEqual(wrong, [], "tests/data/repeat_coverage.json and the code differ:\n" + "\n".join(wrong))

    def test_every_action_is_the_answer_to_something(self):
        named = {one for answer in listed().values() for one in answer.split(", ")}
        self.assertEqual(sorted(actions() - named), [], "an action that covers nothing the code has")


class RuleTests(unittest.TestCase):
    """The rules themselves, on small lists: each way the file can be wrong is said."""

    def test_each_way_to_be_wrong_is_said(self):
        good = {"timer: a": "popup", "timer: b": "popup, menu", "page: c": "not yet: stage 2", "menu: d": "excluded: it ends the program",
                "thread: e": "menu, not yet: stage 3"}
        self.assertEqual(problems(list(good), good, {"popup", "menu"}), [])
        self.assertEqual(len(problems(list(good) + ["timer: new"], good, {"popup", "menu"})), 1, "a new one with no answer")
        self.assertEqual(len(problems(["timer: a", "timer: b", "page: c", "thread: e"], good, {"popup", "menu"})), 1, "a stale one")
        for answer in ("", "pop", "popup, nothing", "excluded:", "excluded: ", "not yet", "not yet: ", "not yet: stage 1",
                       "not yet: stage 9", "nothing, not yet: stage 3", None, []):
            with self.subTest(answer=answer):
                self.assertEqual(len(problems(["timer: a"], {"timer: a": answer}, {"popup", "menu"})), 1)

    def test_a_comment_or_a_text_is_no_timer_and_a_test_is_no_thread(self):
        code = bare('// new Timer()\nvar a = "new Timer()"; /* SetTimer( */ var b = new Timer(); char c = \'"\'; var d = new Timer();')
        self.assertEqual(len(CSHARP.findall(code)), 2)
        rust_code = ('fn a<\'a>(x: &\'a str) { std::thread::spawn(|| {}); }\n// thread::spawn(\nconst T: &str = r#"thread::spawn("#;\n'
                     '#[cfg(test)]\nmod tests { fn b() { std::thread::spawn(|| { }); } }\nfn c() { try_spawn_deep("x", f); }\n')
        found = [one.group() for one in RUST.finditer(without_tests(bare(rust_code, rust=True)))]
        self.assertEqual(found, ["thread::spawn(", "try_spawn_deep("])


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    answers, code = listed() if LIST.is_file() else {}, scan()
    if "--missing" in sys.argv:
        print("\n".join(one for one in problems(code, answers, actions())))
        return
    print(table(answers))
    for name, answer in answers.items():
        if "not yet" in answer:
            print("%-18s %s" % (answer, name))


if __name__ == "__main__":
    if sys.argv[1:] in ([], ["--missing"]):
        main()
    else:
        unittest.main()
