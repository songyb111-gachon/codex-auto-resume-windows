"""Classify repository enumeration sites from their actual root expressions."""
from __future__ import annotations

import ast
from collections import defaultdict
from dataclasses import dataclass
from functools import cache
import posixpath
from pathlib import PurePosixPath
import re
import warnings

import source_layout_move as layout


METHODS = {"glob", "rglob", "walk", "scandir", "listdir", "iterdir", "copytree"}
SCOPES = (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)
COMPREHENSIONS = (ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
OUTPUTS = ("build/cache", "build/dist", "build/stage", "build/advanced",
           "src/rust/target", "src/advanced/rust/target")
PROFILE_KEYS = {"TEMP", "TMP", "TMPDIR", "APPDATA", "LOCALAPPDATA", "USERPROFILE"}


def dotted(node):
    if isinstance(node, ast.Name):
        return node.id
    if isinstance(node, ast.Attribute):
        return dotted(node.value) + "." + node.attr
    return ""


@dataclass(frozen=True, order=True)
class Root:
    kind: str
    path: str

    def child(self, part):
        name = part.replace("\\", "/")
        if name.startswith("/") or ":" in name:
            return None
        path = posixpath.normpath(posixpath.join(self.path, name))
        return None if path == ".." or path.startswith("../") else Root(self.kind, path)


def literal(node):
    return node.value if isinstance(node, ast.Constant) and isinstance(node.value, str) else None


def is_file_selector(node):
    return (isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute)
            and node.func.attr in METHODS and dotted(node.func.value) not in {"ast", "inspect"})


def canonical(name):
    # Also map a directory at the root of a move, which lacks a trailing slash.
    direct = layout.old_path(name)
    if direct != name:
        return direct
    return layout.old_path(name + "/_").removesuffix("/_")


class Module:
    def __init__(self, tree, name, data):
        self.tree, self.name = tree, name
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", SyntaxWarning)
            self.ast = ast.parse(data, filename=name)
        self.parents = {kid: node for node in ast.walk(self.ast) for kid in ast.iter_child_nodes(node)}
        self.bindings = defaultdict(list)
        self.imports = {}
        self.entered = set()
        self.functions = {node.name: node for node in self.ast.body if isinstance(node, ast.FunctionDef)}
        self.classes = {node.name: node for node in self.ast.body if isinstance(node, ast.ClassDef)}
        self.arguments = {}
        for node in ast.walk(self.ast):
            if isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                for target in targets:
                    self.bind(node, target, node.value)
            if isinstance(node, (ast.With, ast.AsyncWith)):
                for item in node.items:
                    if item.optional_vars:
                        self.bind(node, item.optional_vars, item.context_expr)
                        self.entered.add(item.context_expr)
            if isinstance(node, (ast.For, ast.AsyncFor)) and isinstance(node.iter, (ast.List, ast.Tuple)):
                for option in node.iter.elts:
                    self.bind(node, node.target, option)
            if self.scope(node) is self.ast:
                if isinstance(node, ast.Import):
                    for alias in node.names:
                        self.imports[alias.asname or alias.name] = alias.name, None
                if isinstance(node, ast.ImportFrom) and node.module:
                    for alias in node.names:
                        self.imports[alias.asname or alias.name] = node.module, alias.name

    def scope(self, node):
        while node in self.parents:
            node = self.parents[node]
            if isinstance(node, SCOPES):
                return node
        return self.ast

    def bind(self, node, target, value):
        if isinstance(target, (ast.Tuple, ast.List)) and isinstance(value, (ast.Tuple, ast.List)):
            if len(target.elts) == len(value.elts):
                for member, expression in zip(target.elts, value.elts):
                    self.bind(node, member, expression)
            return
        name = dotted(target)
        scope = self.scope(node)
        # Class setup stores paths on self/cls for methods to use later.
        if name.startswith(("self.", "cls.")):
            scope = self.scope(scope)
            name = name.split(".", 1)[1]
        if name and value is not None:
            self.bindings[scope, name].append(value)

    def lookup(self, node, name):
        cursor = node
        evaluating_iter = None
        while cursor in self.parents:
            parent = self.parents[cursor]
            if isinstance(parent, ast.comprehension) and cursor is parent.iter:
                evaluating_iter = parent
            if isinstance(parent, COMPREHENSIONS):
                generators = parent.generators
                if cursor in generators:
                    end = generators.index(cursor) + (cursor is not evaluating_iter)
                    generators = generators[:end]
                for each in reversed(generators):
                    if isinstance(each.target, ast.Name) and each.target.id == name:
                        choices = each.iter.elts if isinstance(each.iter, (ast.List, ast.Tuple, ast.Set)) else []
                        return self, choices
                    if any(isinstance(part, ast.Name) and part.id == name for part in ast.walk(each.target)):
                        return self, []
            cursor = parent
        scope = self.scope(node)
        if name.startswith(("self.", "cls.")):
            name = name.split(".", 1)[1]
            scope = self.scope(scope)
            if isinstance(scope, ast.ClassDef):
                return self.class_binding(scope, name)
        while True:
            candidates = self.bindings.get((scope, name))
            if candidates:
                return self, candidates
            if isinstance(scope, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
                args = scope.args
                bound = [*args.posonlyargs, *args.args, *args.kwonlyargs]
                if name in {arg.arg for arg in bound}:
                    return self, []
            if scope is self.ast:
                break
            scope = self.scope(scope)
        part, _, member = name.partition(".")
        module, exported = self.imported_member(part, member)
        if module is not None:
            return module, module.bindings.get((module.ast, exported), [])
        return self, []

    def imported_member(self, part, member):
        if self.tree is None or part not in self.imports:
            return None, None
        qualified, exported = self.imports[part]
        if exported and member:
            nested = self.tree.imported(f"{qualified}.{exported}", self.name)
            if nested is not None:
                return nested, member
        return self.tree.imported(qualified, self.name), exported or member

    def class_node(self, name):
        part, _, member = name.partition(".")
        if not member and part in self.classes:
            return self, self.classes[part]
        module, exported = self.imported_member(part, member)
        if module is not None:
            return module, module.classes.get(exported)
        return self, None

    def class_binding(self, owner, name, visited=frozenset()):
        if owner in visited:
            return self, []
        own = self.bindings.get((owner, name))
        if own:
            return self, own
        for base in owner.bases:
            module, parent = self.class_node(dotted(base))
            if parent is not None:
                found, expressions = module.class_binding(parent, name, visited | {owner})
                if expressions:
                    return found, expressions
        return self, []

    def class_method(self, owner, name, visited=frozenset()):
        if owner in visited:
            return self, None
        for method in owner.body:
            if isinstance(method, ast.FunctionDef) and method.name == name:
                return self, method
        for base in owner.bases:
            module, parent = self.class_node(dotted(base))
            if parent is not None:
                found, method = module.class_method(parent, name, visited | {owner})
                if method is not None:
                    return found, method
        return self, None

    def enclosing_class(self, node):
        owner = self.scope(node)
        while owner is not self.ast and not isinstance(owner, ast.ClassDef):
            owner = self.scope(owner)
        return owner if isinstance(owner, ast.ClassDef) else None

    def strings(self, node, seen=frozenset()):
        if node is None or node in seen:
            return frozenset()
        value = literal(node)
        if value is not None:
            return frozenset({value})
        name = dotted(node)
        if name:
            module, choices = self.lookup(node, name)
            if choices:
                return self.union(module.strings(choice, seen | {node}) for choice in choices)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            left, right = (self.strings(part, seen | {node}) for part in (node.left, node.right))
            return frozenset(a + b for a in left for b in right)
        return frozenset()

    def roots(self, node, seen=frozenset()):
        if node is None or node in seen:
            return frozenset()
        seen = seen | {node}
        name = dotted(node)
        if isinstance(node, ast.Name):
            given = self.arguments.get((self.scope(node), name))
            if given is not None:
                return given
        if isinstance(node, ast.BoolOp) and isinstance(node.op, ast.Or) and isinstance(node.values[0], ast.Name):
            given = self.arguments.get((self.scope(node), node.values[0].id))
            if given:
                return given
        if name == "__file__":
            return frozenset({Root("repository", self.name)})
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Div):
            return self.children(self.roots(node.left, seen), [node.right])
        if isinstance(node, ast.Subscript) and dotted(node.value) == "os.environ":
            key = literal(node.slice)
            return frozenset({Root("machine directory", key)}) if key in PROFILE_KEYS else frozenset()
        if isinstance(node, ast.Subscript) and isinstance(node.value, ast.Attribute) and node.value.attr == "parents":
            if isinstance(node.slice, ast.Constant) and type(node.slice.value) is int:
                count = node.slice.value + 1
                return self.climb(node.value.value, count, seen)
        if isinstance(node, ast.Attribute) and node.attr == "parent":
            return self.climb(node.value, 1, seen)
        if isinstance(node, ast.Attribute) and node.attr == "name":
            owner = self.roots(node.value, seen)
            if owner and all(root.kind == "temporary handle" for root in owner):
                return frozenset(Root("temporary", root.path) for root in owner)
        if isinstance(node, ast.Attribute) and node.attr == "__file__":
            name = dotted(node.value)
            if self.tree is not None and name in self.imports:
                qualified, exported = self.imports[name]
                module = self.tree.imported(f"{qualified}.{exported}" if exported else qualified, self.name)
                if module is not None:
                    return frozenset({Root("repository", module.name)})
        if isinstance(node, ast.Call):
            return self.called_roots(node, seen)
        if isinstance(node, (ast.Tuple, ast.List, ast.IfExp)):
            elements = (node.body, node.orelse) if isinstance(node, ast.IfExp) else node.elts
            return self.union(self.roots(member, seen) for member in elements)
        if name:
            module, values = self.lookup(node, name)
            if values:
                return self.union(module.roots(value, seen) for value in values)
        if isinstance(node, ast.Attribute):
            prefix, _, member = name.partition(".")
            owner = self.enclosing_class(node) if prefix in {"self", "cls"} else None
            if owner is not None:
                module, method = self.class_method(owner, member)
                if method is not None and any(dotted(each) == "property" for each in method.decorator_list):
                    return self.function_roots(node, module, method, seen, skip=1)
            return self.instance_roots(node, seen)
        return frozenset()

    def instance_roots(self, node, seen):
        name = dotted(node.value)
        if not name:
            return frozenset()
        module, values = self.lookup(node.value, name)
        return self.union(module.constructor_field(value, node.attr, seen) for value in values)

    def constructor_field(self, call, name, seen):
        if not isinstance(call, ast.Call):
            return frozenset()
        module, owner = self.class_node(dotted(call.func))
        if owner is None:
            return frozenset()
        source, values = module.class_binding(owner, name)
        if not values:
            return frozenset()
        init = source.scope(values[0])
        if not isinstance(init, ast.FunctionDef) or init.name != "__init__":
            return frozenset()
        return self.call_values(call, source, init, values, seen, skip=1)

    def call_values(self, call, module, function, values, seen, *, skip=0):
        positional = [*function.args.posonlyargs, *function.args.args][skip:]
        args = call.args if isinstance(call, ast.Call) else []
        keywords = call.keywords if isinstance(call, ast.Call) else []
        if len(args) > len(positional) or any(item.arg is None for item in keywords):
            return frozenset()
        parameters = {param.arg: self.roots(arg, seen) for param, arg in zip(positional, args)}
        parameters.update({item.arg: self.roots(item.value, seen) for item in keywords})
        previous = module.arguments
        module.arguments = {**previous, **{(function, key): value for key, value in parameters.items()}}
        try:
            return self.union(module.roots(value, seen) for value in values)
        finally:
            module.arguments = previous

    def called_roots(self, node, seen):
        func = dotted(node.func)
        prefix, separator, attr = func.partition(".")
        if prefix in self.imports:
            module, exported = self.imports[prefix]
            func = ".".join(part for part in (module, exported, attr if separator else "") if part)
        if func in {"tempfile.mkdtemp", "tempfile.gettempdir"}:
            return frozenset({Root("temporary", ".")})
        if func == "tempfile.TemporaryDirectory":
            kind = "temporary" if node in self.entered else "temporary handle"
            return frozenset({Root(kind, ".")})
        if func in {"Path.home", "pathlib.Path.home"}:
            return frozenset({Root("machine directory", "profile")})
        if func in {"os.environ.get", "os.getenv"} and len(node.args) == 1:
            key = literal(node.args[0])
            return frozenset({Root("machine directory", key)}) if key in PROFILE_KEYS else frozenset()
        if func in {"Path", "pathlib.Path"} and node.args:
            return self.children(self.roots(node.args[0], seen), node.args[1:])
        if func in {"str", "os.fspath", "os.path.abspath", "os.path.realpath", "os.path.normpath"} and len(node.args) == 1:
            return self.roots(node.args[0], seen)
        if func in {"os.path.dirname", "posixpath.dirname"} and len(node.args) == 1:
            return self.climb(node.args[0], 1, seen)
        if func == "os.path.join" and node.args:
            return self.children(self.roots(node.args[0], seen), node.args[1:])
        if isinstance(node.func, ast.Attribute):
            base = node.func.value
            if node.func.attr in {"resolve", "absolute", "as_posix", "expanduser"}:
                return self.roots(base, seen)
            if node.func.attr == "enter_context" and len(node.args) == 1:
                context = self.roots(node.args[0], seen)
                if context and all(root.kind == "temporary handle" for root in context):
                    return frozenset(Root("temporary", root.path) for root in context)
            if node.func.attr in {"joinpath", "with_name"} and node.args:
                start = self.climb(base, 1, seen) if node.func.attr == "with_name" else self.roots(base, seen)
                return self.children(start, node.args)
        return self.provider_roots(node, seen)

    def provider_roots(self, node, seen):
        """Read a path returned or yielded by a fixture provider."""
        name, _, member = dotted(node.func).partition(".")
        owner = self.enclosing_class(node) if name in {"self", "cls"} else None
        if owner is not None:
            module, function = self.class_method(owner, member)
            if function is not None:
                return self.function_roots(node, module, function, seen, skip=1)
        module, function = self, self.functions.get(name) if not member else None
        if function is None:
            module, exported = self.imported_member(name, member)
            if module is not None:
                function = module.functions.get(exported)
        if function is None:
            return frozenset()
        return self.function_roots(node, module, function, seen)

    def function_roots(self, node, module, function, seen, *, skip=0):
        values = []
        for each in ast.walk(function):
            if module.scope(each) is function:
                if isinstance(each, ast.Return) or (node in self.entered and isinstance(each, ast.Yield)):
                    values.append(each.value)
        return self.call_values(node, module, function, values, seen, skip=skip)

    @staticmethod
    def union(groups):
        values = set()
        for group in groups:
            if not group:
                return frozenset()
            values.update(group)
        return frozenset(values)

    def climb(self, node, count, seen):
        roots = self.roots(node, seen)
        if count < 1 or any(root.kind not in {"repository", "temporary"}
                            or count > len(PurePosixPath(root.path).parts) for root in roots):
            return frozenset()
        return frozenset(Root(root.kind, PurePosixPath(root.path).parents[count - 1].as_posix()) for root in roots)

    def children(self, roots, args):
        for arg in args:
            parts = self.strings(arg)
            if not parts:
                return frozenset()
            roots = frozenset(root.child(part) for root in roots for part in parts)
            if None in roots:
                return frozenset()
        return roots

    def selectors(self):
        occurrences = defaultdict(int)
        result = {}
        ordered = sorted(ast.walk(self.ast), key=lambda node: (getattr(node, "lineno", 0), getattr(node, "col_offset", 0)))
        for node in ordered:
            if not isinstance(node, ast.Call):
                continue
            selector = self.filesystem_selector(node) if is_file_selector(node) else self.git_selector(node)
            if selector is None:
                continue
            line, kind, _, _, _ = selector
            scope = self.scope(node)
            names = []
            while scope is not self.ast:
                names.append(getattr(scope, "name", "<lambda>"))
                scope = self.scope(scope)
            key = tuple(reversed(names)), kind
            occurrences[key] += 1
            result[(*key, occurrences[key])] = selector
        return result

    def filesystem_selector(self, node):
        kind = node.func.attr
        module = dotted(node.func.value)
        roots, pattern = node.func.value, None
        if module in {"os", "shutil"}:
            roots = node.args[0] if node.args else None
        elif module == "glob":
            roots = next((item.value for item in node.keywords if item.arg == "root_dir"), None)
        if kind in {"glob", "rglob"}:
            pattern = literal(node.args[0]) if node.args else None
        rest = node.args[2:] if kind == "copytree" else node.args[1:]
        if kind in {"glob", "rglob"} and pattern is None:
            rest = node.args
        controls = (tuple(ast.unparse(argument) for argument in rest),
                    tuple((item.arg, ast.unparse(item.value)) for item in node.keywords if item.arg != "root_dir"))
        return node.lineno, kind, self.roots(roots), pattern, controls

    def git_selector(self, node):
        if not node.args or not isinstance(node.args[0], (ast.List, ast.Tuple)):
            return None
        argv = node.args[0].elts
        tokens = [literal(argument) for argument in argv]
        if not tokens or tokens[0] != "git" or "ls-files" not in tokens:
            return None
        command = tokens.index("ls-files")
        line = argv[command].lineno
        roots = next((item.value for item in node.keywords if item.arg == "cwd"), None)
        if tokens[1:2] == ["-C"]:
            roots = argv[2]
        arguments = [*tokens[command + 1:]]
        split = arguments.index("--") if "--" in arguments else len(arguments)
        switches = arguments[:split]
        paths = tuple(arguments[split + 1:])
        resolved = self.roots(roots)
        if (not set(switches) <= {"-z", "-s", "--stage", "--cached", "--full-name"}
                or any(path is None for path in paths)):
            resolved = frozenset()
        return line, "ls-files", resolved, paths, tuple(switches)


class Tree:
    def __init__(self, root):
        self.root = root
        self.files = set(layout.names(root))
        self.dirs = {".", *layout.path_inventory(self.files)} - self.files
        self.modules = {}

    def module(self, name):
        if name not in self.modules:
            try:
                self.modules[name] = Module(self, name, (self.root / name).read_bytes())
            except (OSError, SyntaxError):
                self.modules[name] = None
        return self.modules[name]

    def imported(self, qualified, importer):
        part = qualified.replace(".", "/")
        siblings = PurePosixPath(importer).parent
        bases = (siblings, PurePosixPath("tests"), PurePosixPath("src/advanced/tests"),
                 PurePosixPath("advanced/tests"), PurePosixPath("scripts/build"), PurePosixPath("build"),
                 PurePosixPath("src"), PurePosixPath("src/advanced/src"), PurePosixPath("advanced/src"))
        matches = {str(base / suffix) for base in bases for suffix in (part + ".py", part + "/__init__.py")} & self.files
        if len(matches) == 1:
            return self.module(matches.pop())
        return None

    @cache
    def members(self, kind, root, pattern):
        if root.path not in self.dirs:
            return None
        if kind == "ls-files":
            paths = layout.git(self.root / root.path, "ls-files", "--full-name", "-z", "--", *pattern)
            return {name for name in paths.decode("utf-8").split("\0") if name}
        directory = PurePosixPath(root.path)
        if kind in {"iterdir", "listdir", "scandir"}:
            return {path for path in self.files | self.dirs if path != root.path
                    and PurePosixPath(path).parent == directory}
        if kind in {"glob", "rglob"} and not pattern:
            return None
        result = set()
        for name in self.files | self.dirs:
            path = PurePosixPath(name)
            if path == directory or not path.is_relative_to(directory):
                continue
            part = path.relative_to(directory)
            if kind == "rglob" and not part.full_match("**/" + pattern):
                continue
            if kind == "glob" and not part.full_match(pattern):
                continue
            result.add(name)
        return result


def same_selection(old, new, before, after):
    """Return the reason a selector is stable, or leave it for a read audit."""
    if old is None:
        return None
    _, kind, left, old_pattern, old_controls = old
    _, _, right, new_pattern, new_controls = new
    if not left or not right or old_controls != new_controls:
        return None
    if all(root.kind == "temporary" for root in left | right):
        # A fixture's selector still needs to agree with the fixture as built.
        # Retain changed relative prefixes for review unless they are moves.
        return ("temporary fixture" if old_pattern == new_pattern
                and {r.path for r in left} == {canonical(r.path) for r in right} else None)
    if all(root.kind == "machine directory" for root in left | right):
        return "same temporary or profile directory" if left == right and old_pattern == new_pattern else None
    if any(root.kind != "repository" for root in left | right):
        return None
    if left == right and old_pattern == new_pattern and all(root.path in OUTPUTS for root in right):
        return "unchanged generated output"
    if (kind in {"glob", "rglob"} and old_pattern is None and new_pattern is None
            or len(left) > 1 or len(right) > 1):
        # For a dynamic pattern, equality of every relative candidate is
        # stronger than equality for any one pattern it can receive. Keep
        # alternative roots distinct so one cannot mask a change in another.
        old_subtrees = relative_candidates(before, left, str)
        new_subtrees = relative_candidates(after, right, canonical)
        return ("same relative subtrees" if old_pattern == new_pattern
                and old_subtrees is not None and old_subtrees == new_subtrees else None)
    left_sets = [before.members(kind, root, old_pattern) for root in left]
    right_sets = [after.members(kind, root, new_pattern) for root in right]
    if None in left_sets or None in right_sets:
        return None
    old_files = set().union(*left_sets)
    new_files = {canonical(name) for name in set().union(*right_sets)}
    if old_files == new_files:
        return "same tracked selection"
    return None


def relative_candidates(tree, roots, identify):
    result = set()
    for root in roots:
        names = tree.members("walk", root, None)
        if names is None:
            return None
        result.update((identify(root.path), PurePosixPath(name).relative_to(root.path).as_posix(), identify(name))
                      for name in names)
    return result


def tracked_candidates(tree, selector, identify):
    if selector is None:
        return None
    _, kind, roots, pattern, _ = selector
    if not roots or any(root.kind != "repository" for root in roots):
        return None
    if kind in {"glob", "rglob"} and pattern is None:
        return None
    files = set()
    for root in roots:
        # Report an absent source directory as an empty candidate set so a
        # stale selector stands out. That is never evidence of equivalence.
        if root.path not in tree.dirs:
            continue
        matched = tree.members(kind, root, pattern)
        if matched is None:
            return None
        files.update(identify(name) for name in matched if name in tree.files)
    return files


def resolve_inventory(before_root, after_root, inventory, witnessed_old=(), *, excluded=()):
    """Pair sites by scope and occurrence, then verify both physical selections."""
    before, after = Tree(before_root), Tree(after_root)
    settled, removed, deltas = {}, {}, {}
    paired = set()

    def remember(file, choices):
        for line, kind, *_ in choices:
            if (file, line) not in witnessed_old:
                removed.setdefault(file, []).append((line, kind))

    for name, sites in inventory.items():
        if not name.endswith(".py"):
            continue
        original = before.module(layout.old_path(name))
        current = after.module(name)
        if original is None or current is None:
            continue
        paired.add(original.name)
        prior = original.selectors()
        following = current.selectors()
        for key, choice in following.items():
            line, kind = choice[:2]
            if (line, kind) in sites:
                reason = same_selection(prior.get(key), choice, before, after)
                if reason:
                    settled[name, line, kind] = reason
                else:
                    left = tracked_candidates(before, prior.get(key), str)
                    right = tracked_candidates(after, choice, canonical)
                    if left is not None and right is not None and left != right:
                        deltas.setdefault(name, []).append({
                            "line": line, "selector": kind,
                            "added": sorted(right - left), "removed": sorted(left - right),
                        })
        remember(original.name, (prior[key] for key in prior.keys() - following.keys()))
    for file in sorted(before.files - paired):
        if not file.endswith(".py") or not file.startswith(("tests/", "src/", "advanced/", "rust/", "build/", "scripts/")):
            continue
        if file.startswith("tests/migration/") or file in excluded:
            continue
        original = before.module(file)
        if original is not None:
            remember(file, original.selectors().values())
    return settled, removed, deltas


PYTHON_PATH_SHAPE = re.compile(r'\.parents\[\d+\]|\.parent\.parent|(?:["\x27])(?:rust|gui|build|advanced)(?:["\x27])')
SHELL_ROOT = re.compile(
    r'''(?ix)(?:\bjoin-path\b[^;#\r\n]*?|\bget-childitem\s+|\bcd\s+|\bworking-directory:\s*|
                \bworkspace:\s*\[\s*|(?:\s|^)(?:=|==|!=|-eq|-ne|-ceq|-cne)\s+|
                \b\w+=|(?:\$\w+|\$\{[^}\r\n]+\})["']?[/\\])
        ["']?(?:rust|advanced|gui|build)(?=["'\s;),\]/\\]|$)|\$PSScriptRoot[^#\r\n]*\.\.[/\\]
        | \bSplit-Path\b[^\r\n]*\$PSScriptRoot
        | (["'])(?:rust|advanced|gui|build)\1 | (?:^|\bin)\s*(?:rust|advanced|gui|build)\s*\)'''
)
RUST_ROOT = re.compile(r'\binclude(?:_str|_bytes)?!|#\[path\s*=|\.ancestors\(|\.parent\(\)\s*\.'
                       r'|(?:"|/)(?:\.\.[/\\]){2,}|\.join\("\.\."\)')
RUST_DIRECT = re.compile(r'(?:\binclude(?:_str|_bytes)?!\s*\(\s*|#\[path\s*=\s*)'
                         r'(?:r#*)?"([^"\r\n]+)"')
RUST_MANIFEST = re.compile(r'env!\("CARGO_MANIFEST_DIR"\)\s*(?:,\s*"([^"\r\n]+)"'
                           r'|\)\s*((?:\.join\(\s*(?:r#*)?"[^"\r\n]+"#*\s*\)\s*)+))')


def rust_anchors(view, name, source):
    cratedir = next((folder.as_posix() for folder in PurePosixPath(name).parents
                     if (folder / "Cargo.toml").as_posix() in view.files), None)
    folder = PurePosixPath(name).parent.as_posix()
    for pattern, anchored in ((RUST_DIRECT, folder), (RUST_MANIFEST, cratedir)):
        if anchored is None:
            continue
        for match in pattern.finditer(source):
            if pattern is RUST_MANIFEST and match[2] is not None:
                parts = re.findall(r'"([^"\r\n]+)"', match[2])
            else:
                parts = [match[1].lstrip("/\\")]
            path = posixpath.normpath(posixpath.join(anchored, *(value.replace("\\", "/") for value in parts)))
            line = source.count("\n", 0, match.start()) + 1
            yield name, line, "Rust anchored path", match[0], [
                ("repository", path, path in view.files or path in view.dirs)]


def path_shapes(root):
    """List path arithmetic, fixture copies and native paths for review."""
    view = Tree(root)
    for name in sorted(view.files):
        if not name.startswith(("tests/", "src/", "advanced/", "rust/", "gui/", "scripts/", "build/", ".github/")):
            continue
        if name.startswith("tests/migration/"):
            continue
        path = root / name
        if path.suffix not in (".py", ".rs", ".ps1", ".sh", ".yml", ".yaml"):
            continue
        source = path.read_text(encoding="utf-8-sig")
        if path.suffix == ".py":
            module = view.module(name)
            if module is None:
                yield name, 0, "unparsed source", source[:0], []
                continue
            for node in ast.walk(module.ast):
                parent = module.parents.get(node)
                parts = isinstance(node, ast.BinOp) and isinstance(node.op, ast.Div)
                copied = isinstance(node, ast.Call) and dotted(node.func) in {"shutil.copytree", "shutil.copyfile"}
                helper = (isinstance(node, ast.Call) and name == "tests/test_setup_progress_window.py"
                          and dotted(node.func) == "_text")
                climb = ((isinstance(node, ast.Subscript) and dotted(node.value).endswith(".parents"))
                         or isinstance(node, ast.Attribute) and node.attr == "parent")
                joined = isinstance(node, ast.Call) and dotted(node.func).endswith((".join", ".joinpath"))
                if not (parts or copied or climb or joined or helper):
                    continue
                if parts and isinstance(parent, ast.BinOp) and isinstance(parent.op, ast.Div):
                    continue
                spelling = ast.unparse(node)
                if not copied and not PYTHON_PATH_SHAPE.search(spelling):
                    continue
                relevant = node.args[0] if copied and node.args else node
                targets = (sorted(module.children(frozenset({Root("repository", ".")}), node.args))
                           if helper else sorted(module.roots(relevant)))
                verdict = ("copy source" if copied else "Python path")
                yield name, node.lineno, verdict, spelling, [
                    (value.kind, value.path, value.kind != "repository"
                     or value.path in view.files or value.path in view.dirs) for value in targets]
        else:
            shape = RUST_ROOT if path.suffix == ".rs" else SHELL_ROOT
            if path.suffix == ".rs":
                yield from rust_anchors(view, name, source)
            for index, line in enumerate(source.splitlines(), 1):
                if shape.search(line) and not line.lstrip().startswith(("##", "//", "# ")):
                    yield name, index, "Rust path" if path.suffix == ".rs" else "shell path or value", line.strip(), []
