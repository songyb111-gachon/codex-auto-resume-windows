"""A workflow's `if:` read as the runner reads it, for the values a test gives - without running any code.

The subset GitHub's expressions that the release workflow's conditions use: `!`, `&&`, `||`, parentheses, `==` and `!=`,
'single-quoted' strings, true/false/null, dotted context names (github.event.repository.private, needs.test.result,
vars.ATTEST_PRIVATE, github.ref), and the functions cancelled(), success(), always() and startsWith(). A name the test does
not give, or anything else, is refused: a condition this reader cannot read is a condition no test holds.

Not a test module (no `test_` prefix).
"""
from __future__ import annotations

import re

_TOKEN = re.compile(r"\s*(?:(?P<op>&&|\|\||==|!=|!|\(|\)|,)|(?P<string>'(?:[^']|'')*')|(?P<name>[A-Za-z_][A-Za-z0-9_.-]*))")


def _tokens(text: str) -> list:
    found, at = [], 0
    text = text.strip()
    while at < len(text):
        match = _TOKEN.match(text, at)
        if match is None or match.end() == at:
            raise ValueError("cannot read %r at %d" % (text, at))
        kind = match.lastgroup
        found.append((kind, match.group(kind)))
        at = match.end()
    return found


def evaluate(condition: str, values: dict):
    """The condition's value. `condition` may be wrapped in ${{ }}; `values` maps each context name, and each function
    the condition calls with no argument (as 'cancelled()'), to its value."""
    condition = condition.strip()
    if condition.startswith("${{") and condition.endswith("}}"):
        condition = condition[3:-2]
    tokens = _tokens(condition)
    position = [0]

    def peek():
        return tokens[position[0]] if position[0] < len(tokens) else (None, None)

    def take(expected=None):
        token = peek()
        if token[0] is None or (expected is not None and token[1] != expected):
            raise ValueError("expected %r in %r" % (expected, condition))
        position[0] += 1
        return token

    def either():
        value = both()
        while peek() == ("op", "||"):
            take()
            right = both()
            value = value or right
        return value

    def both():
        value = compared()
        while peek() == ("op", "&&"):
            take()
            right = compared()
            value = value and right
        return value

    def compared():
        left = unary()
        if peek() in (("op", "=="), ("op", "!=")):
            operator = take()[1]
            right = unary()
            equal = _loose(left) == _loose(right)
            return equal if operator == "==" else not equal
        return left

    def unary():
        if peek() == ("op", "!"):
            take()
            return not unary()
        return primary()

    def primary():
        kind, value = take()
        if (kind, value) == ("op", "("):
            inner = either()
            take(")")
            return inner
        if kind == "string":
            return value[1:-1].replace("''", "'")
        if kind != "name":
            raise ValueError("unexpected %r in %r" % (value, condition))
        if value in ("true", "false"):
            return value == "true"
        if value == "null":
            return None
        if peek() == ("op", "("):
            take()
            arguments = []
            while peek() != ("op", ")"):
                arguments.append(either())
                if peek() == ("op", ","):
                    take()
            take(")")
            if value == "startsWith":
                return str(arguments[0]).lower().startswith(str(arguments[1]).lower())
            key = value + "()"
            if arguments or key not in values:
                raise ValueError("a function this reader is not given: %s" % value)
            return values[key]
        if value not in values:
            raise ValueError("a name this reader is not given: %s" % value)
        return values[value]

    result = either()
    if position[0] != len(tokens):
        raise ValueError("left over in %r" % condition)
    return result


def _loose(value):
    """`==` as the runner compares: strings without regard to case, the rest as they are."""
    return value.lower() if isinstance(value, str) else value
