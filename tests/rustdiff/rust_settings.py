"""The Rust-only settings, checked before comparing every other byte to v0.6.26.

Work on the Rust answer so older intended differences (including digests) still
see exactly the bytes they pinned. Never change an input or the reference.
"""
from __future__ import annotations

import json

# Name, default, insert before, schema type, group.
ADDITIONS = (
    ("allow_agent_created_threads", False, "theme", "boolean", "limits"),
)
DESCRIPTION = ("Allow recovery of agent-created desktop conversations regardless of "
               "the turn trigger. Other eligibility and recovery checks still apply.")

BUNDLE = b'{\r\n "format": "codex-auto-resume-diagnostics/1",\r\n'


def _check(actual, required):
    if actual != required:
        raise AssertionError("Rust-only settings differ in presence, order or value")


def wire(data: bytes) -> bytes:
    """Check full maps, describe rows and MCP tool properties, including nested JSON strings."""
    if b"theme" not in data:
        return data
    for name, default, before, kind, group in ADDITIONS:
        for compact in (False, True):
            comma, colon = (",", ":") if compact else (", ", ": ")
            def dump(value):
                return json.dumps(value, separators=(comma, colon))

            def pair(key, value):
                return dump(key) + colon + dump(value)

            shapes = [
                (pair("start_with_codex", flag), pair(name, default), dump(before) + colon)
                for flag in (True, False)
            ]
            shapes += [
                (dump(dict(name="notification_card", default=True, type="boolean", group="windows")),
                 dump(dict(name=name, default=default, type=kind, group=group)), "{" + pair("name", before)),
                (pair("notifications", dict(type="boolean", description="See the settings documentation.")),
                 pair(name, dict(type=kind, description=DESCRIPTION)), dump(before) + colon + "{"),
            ]
            for left, extra, right in shapes:
                plain = (left + comma + right).encode()
                added = (left + comma + extra + comma + right).encode()
                for _ in range(3):
                    if plain in data:
                        raise AssertionError("missing Rust-only setting before " + before)
                    data = data.replace(added, plain)
                    plain, added = (part.replace(b"\\", b"\\\\").replace(b'"', b'\\"') for part in (plain, added))
    return data


def saved(data: bytes) -> bytes:
    """settings.save emits sorted, indented UTF-8. Only a new write has this contract."""
    for name, default, _, _, _ in ADDITIONS:
        first = b'{\n  "ask_after_sleep_minutes": '
        extra = ('{\n  %s: %s,\n  "ask_after_sleep_minutes": ' % (json.dumps(name), json.dumps(default))).encode()
        _check(data.startswith(extra), True)
        data = first + data[len(extra):]
    return data


def bundle(data: bytes) -> bytes:
    """A diagnostics bundle holds the settings map one level deep, as its writer indents it."""
    for name, default, before, _, _ in ADDITIONS:
        right = ("\r\n  %s: " % json.dumps(before)).encode()
        extra = ("\r\n  %s: %s," % (json.dumps(name), json.dumps(default))).encode()
        lefts = [("\r\n  %s: %s," % (json.dumps("start_with_codex"), json.dumps(flag))).encode() for flag in (True, False)]
        _check(sum(data.count(left + extra + right) for left in lefts), data.count(right))
        data = data.replace(extra + right, right)
    return data


def without(values: dict) -> dict:
    """A full settings map whose keys were sorted: the rest of it, each addition there at its default."""
    values = dict(values)
    for name, default, _, _, _ in ADDITIONS:
        _check(name in values and values.pop(name) is default, True)
    return values


def known(values: dict) -> dict:
    """A full settings map of the reference as the Rust core holds it: what it lacks, at its default and in its place."""
    result = {}
    for key, value in values.items():
        for name, default, before, _, _ in ADDITIONS:
            if key == before and name not in values:
                result[name] = default
        result[key] = value
    return result


def files(made, initial):
    """Leave pre-existing files alone, including old settings a read must not rewrite."""
    for path, data in made.items():
        if path.endswith("config/settings.json") and initial.get(path) != data:
            made[path] = saved(data)
        elif data.startswith(BUNDLE) and initial.get(path) != data:
            made[path] = bundle(data)


def answer(case, got):
    """Policy cases also carry the file bytes as hexadecimal."""
    op = case[0]
    if op == "settings.bytes" and "ok" in got:
        return {"ok": saved(bytes.fromhex(got["ok"])).hex()}
    if op in ("settings.file", "config.file") and "ok" in got:
        after = got["ok"]["after"]
        if (case[2] in ("save", "update") and "ok" in got["ok"]["result"]):
            after["file"] = saved(bytes.fromhex(after["file"])).hex()
    return project(got)


def project(value):
    if isinstance(value, dict):
        result = {}
        for key, item in value.items():
            if key == "theme" and "start_with_codex" in value and "recover_usage_limit" in value:
                for name, default, before, _, _ in ADDITIONS:
                    _check(key, before)
                    _check(next(reversed(result)), name)
                    _check(result.pop(name) is default, True)
            result[key] = project(item)
        return result
    if isinstance(value, list):
        result = []
        for item in value:
            if isinstance(item, dict) and item.get("name") == "theme" and "group" in item:
                for name, default, before, kind, group in ADDITIONS:
                    _check(item["name"], before)
                    _check(json.dumps(result.pop()), json.dumps(dict(name=name, default=default, type=kind, group=group)))
            result.append(project(item))
        return result
    return value
