"""The Rust core's own source, read the way the structure tests read it (the twin of srcscan.py for src/rust/ and src/advanced/rust/).

Python standard library only, and no cargo: the manifests are parsed with tomllib and the sources are tokenised here,
because a structure test has to run where only Python is. The tokeniser knows what the checks need and no more: comments,
string literals (plain, raw and byte), characters and lifetimes, identifiers, numbers and single punctuation marks, with the
line each begins on. Items marked `#[cfg(test)]` or `#[test]` are cut out, so a scan sees what ships.

A scan over nothing passes every assertion of absence, so every listing here raises when it finds none of what it is
asked for (a renamed crate fails loudly instead of being skipped), as srcscan.py does.

Not a test module (no `test_` prefix), so discovery does not collect it. A tree can be read from another root, and its
files can be replaced or added in memory (`Tree(root, overrides={...})`): that is how test_rust_structure shows each check
fails when the thing it holds breaks, without copying the sources.
"""
from __future__ import annotations

from collections import namedtuple
import os
from pathlib import Path
import posixpath
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
WORKSPACES = {"standard": "src/rust", "advanced": "src/advanced/rust"}

Token = namedtuple("Token", "kind text line")      # kind: id, str, num, life, punct
Fn = namedtuple("Fn", "name owner start body_start body_end")   # token indices; owner: the impl's type or ""


def modules(folder: Path) -> set[Path]:
    """Follow ordinary and explicitly named Rust modules, including test-only sources."""
    pending = [(p, p.parent) for p in (folder / "lib.rs", folder / "main.rs", *(folder / "bin").glob("*.rs"))
               if p.is_file()]
    seen = set()
    declaration = re.compile(r'(?m)^(?:[ \t]*#\[path\s*=\s*"([^"]+)"\]\s*)?'
                             r'([ \t]*)(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;')
    inline = re.compile(r'(?m)^([ \t]*)(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{')

    def around(text, at, indent):
        """The inline modules a declaration at this indent stands in, outermost first: each is a folder of its file."""
        names = []
        for block in reversed(list(inline.finditer(text, 0, at))):
            if len(block[1]) < indent:
                indent = len(block[1])
                names.insert(0, block[2])
        return names

    while pending:
        path, base = pending.pop()
        if path in seen:
            continue
        seen.add(path)
        text = path.read_text(encoding="utf-8")
        for found in declaration.finditer(text):
            named, indent, name = found.groups()
            if named:
                child = (path.parent / named).resolve()
                pending.append((child, child.parent))
            else:
                folder = base.joinpath(*around(text, found.start(2), len(indent)), name)
                flat = folder.with_suffix(".rs")
                pending.append((flat if flat.is_file() else folder / "mod.rs", folder))
    return seen


class ScanError(RuntimeError):
    """The source could not be read, or a listing found nothing. Never caught: a scan over nothing proves nothing."""


_MASTER = re.compile(
    r"(?P<ws>[ \t\r]+)|(?P<nl>\n)|(?P<lc>//[^\n]*)|(?P<bc>/\*)"
    r"|(?P<raw>b?r#*\")"
    r"|(?P<str>b?\"(?:[^\"\\]|\\.)*\")"
    r"|(?P<chr>'(?:\\(?:x[0-9A-Fa-f]{2}|u\{[0-9A-Fa-f_]+\}|.)|[^\\'\n])')"
    r"|(?P<life>'[A-Za-z_][A-Za-z0-9_]*)"
    r"|(?P<id>(?:r#)?[A-Za-z_][A-Za-z0-9_]*)|(?P<num>[0-9][A-Za-z0-9_]*)|(?P<p>.)", re.S)


def tokenize(text: str, spans: list[tuple[int, int]] | None = None) -> list[Token]:
    out: list[Token] = []
    match, n, i, line = _MASTER.match, len(text), 0, 1
    def append(token):
        out.append(token)
        if spans is not None:
            spans.append((found.start(), i))

    while i < n:
        found = match(text, i)
        kind = found.lastgroup
        i = found.end()
        if kind == "ws":
            continue
        if kind == "nl":
            line += 1
        elif kind == "id":
            append(Token("id", found.group(), line))
        elif kind == "p":
            append(Token("punct", found.group(), line))
        elif kind == "str":
            body = found.group()
            append(Token("str", body[body.index('"') + 1:-1], line))
            line += body.count("\n")
        elif kind == "num":
            append(Token("num", found.group(), line))
        elif kind == "lc":
            continue
        elif kind == "bc":
            depth, j = 1, i
            while j < n and depth:
                a, b = text.find("/*", j), text.find("*/", j)
                if b < 0:
                    j = n
                elif 0 <= a < b:
                    depth, j = depth + 1, a + 2
                else:
                    depth, j = depth - 1, b + 2
            line += text.count("\n", found.start(), j)
            i = j
        elif kind == "raw":
            close = '"' + "#" * (found.group().count("#"))
            j = text.find(close, i)
            j = n if j < 0 else j
            body = text[i:j]
            start_line = line
            line += text.count("\n", i, j)
            i = min(n, j + len(close))
            append(Token("str", body, start_line))
        elif kind == "chr":
            append(Token("str", "", line))           # a character: never a word the checks look for
        else:
            append(Token("life", found.group(), line))
    return out


_OPEN, _CLOSE = {"(": ")", "[": "]", "{": "}"}, {")": "(", "]": "[", "}": "{"}


def matching(tokens: list[Token]) -> dict[int, int]:
    """Index of each opening bracket -> index of its closing one (both directions)."""
    pairs: dict[int, int] = {}
    stack: list[int] = []
    for index, token in enumerate(tokens):
        if token.kind != "punct":
            continue
        if token.text in _OPEN:
            stack.append(index)
        elif token.text in _CLOSE:
            if not stack or tokens[stack[-1]].text != _CLOSE[token.text]:
                raise ScanError("unbalanced %r at line %d" % (token.text, token.line))
            opened = stack.pop()
            pairs[opened], pairs[index] = index, opened
    if stack:
        raise ScanError("unclosed %r at line %d" % (tokens[stack[-1]].text, tokens[stack[-1]].line))
    return pairs


_TEST_MODULE = re.compile(r"cfg\([^\]]*\btest\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;")
_BLOCK_ITEMS = {"mod", "fn", "impl", "trait", "struct", "enum", "union", "extern", "macro_rules"}


def _is_test_attribute(tokens: list[Token], start: int, end: int) -> bool:
    """`#[test]`, or a `#[cfg(...)]` that names `test` outside a `not(...)`."""
    words = [t.text for t in tokens[start:end] if t.kind == "id"]
    if words == ["test"]:
        return True
    if words[:1] != ["cfg"]:
        return False
    for index, word in enumerate(words):
        if word == "test" and "not" not in words[:index]:
            return True
    return False


def cut_tests(tokens: list[Token]) -> list[Token]:
    """The tokens without any item marked as test-only (an inner `#![cfg(test)]` empties the file)."""
    pairs = matching(tokens)
    keep = [True] * len(tokens)
    i, n = 0, len(tokens)
    while i < n:
        token = tokens[i]
        if token.kind == "punct" and token.text == "#":
            inner = i + 1 < n and tokens[i + 1].text == "!"
            open_at = i + (2 if inner else 1)
            if open_at < n and tokens[open_at].text == "[":
                close = pairs[open_at]
                if _is_test_attribute(tokens, open_at + 1, close):
                    if inner:
                        return []
                    end = _item_end(tokens, pairs, close + 1)
                    for k in range(i, end):
                        keep[k] = False
                    i = end
                    continue
                i = close + 1
                continue
        i += 1
    return [t for t, k in zip(tokens, keep) if k]


def product_text(text: str) -> str:
    """Keep source spelling and line numbers, blanking the test-only items cut by the reader."""
    spans = []
    tokens = tokenize(text, spans)
    kept = {id(token) for token in cut_tests(tokens)}
    parts, end = [], 0
    start = None
    for token, (left, right) in zip(tokens, spans):
        if id(token) not in kept:
            if start is None:
                start = left
            stop = right
        elif start is not None:
            parts.extend((text[end:start], re.sub(r"[^\r\n]", " ", text[start:stop])))
            end, start = stop, None
    if start is not None:
        parts.extend((text[end:start], re.sub(r"[^\r\n]", " ", text[start:stop])))
        end = stop
    parts.append(text[end:])
    return "".join(parts)


def _test_only(tokens: list[Token], start: int, end: int) -> bool:
    """`#[cfg(test)]` or `#[cfg(all(test, ...))]`: compiled for tests alone. One a feature can turn on too is not."""
    words = [t.text for t in tokens[start:end] if t.kind == "id"]
    return words == ["cfg", "test"] or (words[:3] == ["cfg", "all", "test"] and not {"any", "not"} & set(words))


def module_files(rel: str, text: str) -> tuple[set[str], set[str]]:
    """The files `mod x;` declarations of this file (outside any block) are written in: (those compiled for tests alone,
    every other one). A comment or a text declares nothing."""
    tokens = tokenize(text)
    pairs = matching(tokens)
    only_tests, others = set(), set()
    folder, _, name = rel.rpartition("/")
    if name not in ("mod.rs", "lib.rs", "main.rs"):
        folder = rel[:-len(".rs")]
    i, n, test, path = 0, len(tokens), False, None
    while i < n:
        token = tokens[i]
        if token.kind == "punct" and token.text == "#" and i + 1 < n and tokens[i + 1].text == "[":
            close = pairs[i + 1]
            test = test or _test_only(tokens, i + 2, close)
            if tokens[i + 2].text == "path":
                path = tokens[close - 1].text.strip('"')
            i = close + 1
            continue
        if token.kind == "id" and token.text == "mod" and i + 2 < n and tokens[i + 2].text == ";":
            stem = tokens[i + 1].text
            found = ({posixpath.normpath(rel.rpartition("/")[0] + "/" + path)} if path is not None
                     else {"%s/%s.rs" % (folder, stem), "%s/%s/mod.rs" % (folder, stem)})
            (only_tests if test else others).update(found)
        if token.kind == "punct" and token.text in _OPEN:
            i = pairs[i]
        if tokens[i].text in (";", "}"):
            test, path = False, None
        i += 1
    return only_tests, others


def _item_end(tokens: list[Token], pairs: dict[int, int], start: int) -> int:
    """One past the item that begins at `start` (further attributes included). A field, a variant or an arm ends at its
    comma or, with none, before the bracket that closes what holds it: nothing after it is the test's."""
    i, n = start, len(tokens)
    words: list[str] = []
    angles = 0
    while i < n:
        token = tokens[i]
        if token.kind == "punct" and token.text in _CLOSE:
            return i
        if token.kind == "punct" and token.text in "<>" and tokens[i - 1].text not in ("-", "="):
            angles += 1 if token.text == "<" else -1
        if token.kind == "punct" and token.text == "," and angles <= 0 and not _named_item(words):
            return i + 1
        if token.kind == "punct" and token.text == "#" and i + 1 < n and tokens[i + 1].text == "[":
            i = pairs[i + 1] + 1
            continue
        if token.kind == "punct" and token.text in _OPEN:
            after_bang = i > 0 and tokens[i - 1].text == "!"      # `thread_local! { ... }` ends at its brace
            i = pairs[i] + 1
            if token.text == "{" and (after_bang or _block_item(words)):
                return i
            continue
        if token.kind == "punct" and token.text == ";":
            return i + 1
        if token.kind == "id":
            words.append(token.text)
        i += 1
    return n


def _named_item(words: list[str]) -> bool:
    """An item or a statement that its keyword opens: a comma in it (`where A: X, B: Y`) ends nothing."""
    first = next((w for w in words if w not in ("pub", "crate", "super", "self", "in", "unsafe", "async", "default")), "")
    return first in _BLOCK_ITEMS | {"const", "static", "type", "use", "let"}


def _block_item(words: list[str]) -> bool:
    for word in words:
        if word in ("pub", "crate", "super", "self", "in", "unsafe", "async", "default"):
            continue
        if word == "const":
            return "fn" in words
        return word in _BLOCK_ITEMS
    return False


class Source:
    """One file's tokens (test-only items cut), its functions, and which function holds each token."""

    def __init__(self, text: str, where: str):
        self.where = where
        try:
            self.tokens = cut_tests(tokenize(text))
            self.pairs = matching(self.tokens)
        except ScanError as error:
            raise ScanError("%s: %s" % (where, error)) from None
        self.fns = self._functions()
        self.holder = [-1] * len(self.tokens)
        for number, fn in enumerate(self.fns):        # outer functions first, so an inner one paints over
            for k in range(fn.body_start, fn.body_end + 1):
                self.holder[k] = number

    def _owner(self, after: int, stop: int) -> str:
        """The last segment of the type path an `impl` names, between token `after` and `stop` (`impl<T> Tr for a::B<T>`
        reads `B`; `impl X` reads `X`). Where the header has a `for`, the path after it."""
        tokens, at = self.tokens, after
        for k in range(after, stop):
            if tokens[k].kind == "id" and tokens[k].text == "for":
                at = k + 1
        if tokens[after].text == "<" and at == after:        # impl<T: ...> Type: skip the generics
            depth = 0
            for k in range(after, stop):
                depth += {"<": 1, ">": -1}.get(tokens[k].text, 0)
                if depth == 0:
                    at = k + 1
                    break
        name = ""
        while at < stop:
            token = tokens[at]
            if token.kind == "id" and token.text not in ("dyn", "mut", "const", "unsafe", "where"):
                name = token.text
                if at + 2 < stop and tokens[at + 1].text == ":" and tokens[at + 2].text == ":":
                    at += 3
                    continue
                return name
            if token.text in "&'" or token.kind == "life":
                at += 1
                continue
            at += 1
        return name

    def _functions(self) -> list[Fn]:
        tokens, pairs, found = self.tokens, self.pairs, []
        impls: list[tuple[int, int, str]] = []
        for index, token in enumerate(tokens):
            if token.kind == "id" and token.text in ("impl", "trait") and (
                    index == 0 or tokens[index - 1].text != "."):
                at = index + 1
                while at < len(tokens) and tokens[at].text not in ("{", ";"):
                    at = pairs[at] + 1 if tokens[at].text in "([" else at + 1
                if at < len(tokens) and tokens[at].text == "{":
                    owner = self._owner(index + 1, at) if token.text == "impl" else (
                        tokens[index + 1].text if tokens[index + 1].kind == "id" else "")
                    impls.append((at, pairs[at], owner))
        for index, token in enumerate(tokens):
            if token.kind != "id" or token.text != "fn" or index + 1 >= len(tokens) or tokens[index + 1].kind != "id":
                continue
            at = index + 2
            while at < len(tokens) and tokens[at].text not in ("{", ";"):
                at = pairs[at] + 1 if tokens[at].text in "([" else at + 1
            if at >= len(tokens) or tokens[at].text != "{":
                continue                                  # a declaration with no body
            owner = ""
            for opened, closed, name in impls:
                if opened < index < closed:
                    owner = name
            found.append(Fn(tokens[index + 1].text, owner, index, at, pairs[at]))
        return found

    def qualified(self, index: int) -> str:
        """`Owner::name` of the function that holds token `index`, or `` where none does (a constant, a type)."""
        number = self.holder[index]
        if number < 0:
            return ""
        fn = self.fns[number]
        return "%s::%s" % (fn.owner, fn.name) if fn.owner else fn.name

    def strings(self):
        """(index, text, qualified function) for every string literal."""
        return [(i, t.text, self.qualified(i)) for i, t in enumerate(self.tokens) if t.kind == "str"]

    def calls(self, names=None):
        """(index, name, argument count, qualified function) for every method call `.name(...)` and path call
        `::name(...)`; `names` limits it. A call of no arguments has count 0."""
        out, tokens = [], self.tokens
        for i in range(1, len(tokens) - 1):
            token = tokens[i]
            if token.kind != "id" or tokens[i + 1].text != "(" or tokens[i - 1].text not in (".", ":"):
                continue
            if names is not None and token.text not in names:
                continue
            out.append((i, token.text, self.arguments(i + 1), self.qualified(i)))
        return out

    def argument_tokens(self, open_at: int) -> list[list[Token]]:
        """The tokens of each argument of the call whose `(` is token `open_at`."""
        close, depth, out, current = self.pairs[open_at], 0, [], []
        for k in range(open_at + 1, close):
            tk = self.tokens[k]
            if tk.kind == "punct" and tk.text in _OPEN:
                depth += 1
            elif tk.kind == "punct" and tk.text in _CLOSE:
                depth -= 1
            if tk.kind == "punct" and tk.text == "," and depth == 0:
                out.append(current)
                current = []
            else:
                current.append(tk)
        if current:
            out.append(current)
        return out

    def arguments(self, open_at: int) -> int:
        return len(self.argument_tokens(open_at))

    def words(self) -> set[str]:
        return {t.text for t in self.tokens if t.kind == "id"}


def parse_manifest(text: str, where: str) -> dict:
    try:
        return tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise ScanError("%s: %s" % (where, error)) from None


def dependencies(manifest: dict) -> dict[str, set[str]]:
    """{'normal': names, 'build': names, 'dev': names} of the crates a manifest depends on (the crate's own name where
    `package = ` renames one), across the plain tables and every `[target.*]` table."""
    tables = {"normal": [], "build": [], "dev": []}
    keys = {"dependencies": "normal", "build-dependencies": "build", "dev-dependencies": "dev"}
    for key, kind in keys.items():
        tables[kind].append(manifest.get(key, {}))
    for target in manifest.get("target", {}).values():
        for key, kind in keys.items():
            tables[kind].append(target.get(key, {}))
    out = {}
    for kind, group in tables.items():
        names = set()
        for table in group:
            for name, spec in table.items():
                names.add(spec.get("package", name) if isinstance(spec, dict) else name)
        out[kind] = names
    return out


class Tree:
    """A checkout's two Rust workspaces. `overrides` replaces the text of files (keys: forward-slash paths from the root)
    and `added` makes files that are not on disk, so a check can be shown to fail on a tree broken in one place."""

    SKIP_DIRS = {"target", "tests", "examples", "benches", ".cargo"}

    def __init__(self, root: Path = ROOT, overrides: dict[str, str] | None = None, base: "Tree | None" = None):
        """`base`: a tree over the same root whose tokenised files this one reuses, except the ones it overrides."""
        self.root = Path(root)
        self.overrides = dict(overrides or {})
        self._shared: dict[str, Source] = base._shared if base is not None else {}
        self._own: dict[str, Source] = {}
        self._texts: dict[str, str] = base._texts if base is not None else {}        # files as they are on disk
        self._listings: dict[str, list[str]] = base._listings if base is not None else {}
        self._parsed: dict[str, dict] = base._parsed if base is not None else {}      # manifests as they are on disk
        self._modules: dict[str, tuple] = base._modules if base is not None else {}   # module_files, as on disk

    def read(self, rel: str) -> str:
        if rel in self.overrides:
            return self.overrides[rel]
        if rel not in self._texts:
            path = self.root / rel
            if not path.is_file():
                raise ScanError("%s is not a file here" % rel)
            self._texts[rel] = path.read_bytes().decode("utf-8").replace("\r\n", "\n")
        return self._texts[rel]

    def exists(self, rel: str) -> bool:
        return rel in self.overrides or (self.root / rel).is_file()

    def crates(self, workspace: str) -> dict[str, str]:
        """{crate name: crate folder, from the root} of a workspace, from its manifests."""
        base = WORKSPACES[workspace] + "/crates"
        found = {}
        folder = self.root / base
        if not folder.is_dir():
            raise ScanError("%s is not a folder here" % base)
        names = {p.name for p in folder.iterdir() if (p / "Cargo.toml").is_file()}
        names |= {rel.split("/")[-2] for rel in self.overrides if rel.startswith(base + "/") and rel.endswith("/Cargo.toml")}
        for name in sorted(names):
            manifest = self.manifest("%s/%s" % (base, name))
            package = manifest.get("package", {}).get("name")
            if package != name:
                raise ScanError("%s/%s names itself %r" % (base, name, package))
            found[package] = "%s/%s" % (base, name)
        if not found:
            raise ScanError("no crate under %s" % base)
        return found

    def manifest(self, folder: str) -> dict:
        rel = folder + "/Cargo.toml"
        if rel in self.overrides:
            return parse_manifest(self.read(rel), folder)
        if rel not in self._parsed:
            self._parsed[rel] = parse_manifest(self.read(rel), folder)
        return self._parsed[rel]

    def product_files(self, folder: str) -> list[str]:
        """The `.rs` files of one crate that ship: everything under src/ (and its build script)."""
        if folder not in self._listings:
            on_disk = set()
            top = self.root / folder / "src"
            if top.is_dir():
                for where, dirs, files in os.walk(top):
                    dirs[:] = [d for d in dirs if d not in self.SKIP_DIRS]
                    for name in files:
                        if name.endswith(".rs"):
                            on_disk.add(Path(where, name).relative_to(self.root).as_posix())
            self._listings[folder] = sorted(on_disk)
        found = set(self._listings[folder])
        found |= {rel for rel in self.overrides if rel.startswith(folder + "/src/") and rel.endswith(".rs")}
        if not found:
            raise ScanError("no Rust source under %s/src" % folder)
        return sorted(found)

    def modules(self, rel: str) -> tuple[set[str], set[str]]:
        """`module_files` of one file."""
        if rel in self.overrides:
            return module_files(rel, self.read(rel))
        if rel not in self._modules:
            self._modules[rel] = module_files(rel, self.read(rel))
        return self._modules[rel]

    def test_files(self, folder: str) -> set[str]:
        """The files under one crate's src/ that no shipped build compiles: each declared by `#[cfg(test)] mod x;` (or
        within such a file) and by nothing else. The declaration says it, never the file's name."""
        files = self.product_files(folder)
        only_tests, others = set(), set()
        for rel in files:
            text = self.read(rel)
            if _TEST_MODULE.search(text) or "#[path" in text:
                found = self.modules(rel)
                only_tests |= found[0]
                others |= found[1]
        known = {rel for rel in files if rel in only_tests - others}
        waiting = sorted(known)
        while waiting:
            for rel in set().union(*self.modules(waiting.pop())) & set(files) - known - others:
                known.add(rel)
                waiting.append(rel)
        return known

    def source(self, rel: str) -> Source:
        cache = self._own if rel in self.overrides else self._shared
        if rel not in cache:
            cache[rel] = Source(self.read(rel), rel)
        return cache[rel]

    def product(self, workspace: str, only=None, containing=None):
        """(crate, file, Source) for every shipped source file of a workspace. `only` limits it to named crates;
        `containing` (a compiled regular expression) to the files whose raw text it finds something in - a file that
        cannot hold what a check looks for is not tokenised, which keeps a scan of the whole workspace to seconds."""
        out = []
        for crate, folder in self.crates(workspace).items():
            if only is not None and crate not in only:
                continue
            files = self.product_files(folder)
            if not files:
                raise ScanError("%s has no source file under src/" % crate)
            for rel in files:
                if containing is None or containing.search(self.read(rel)):
                    out.append((crate, rel, self.source(rel)))
        return out
