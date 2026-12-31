"""The native tray's DLL signatures and wire vocabulary must agree with the core."""
from __future__ import annotations

from scripts.build import ref26
import ast
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "src" / "rust" / "crates"
ABI = CRATES / "car-host" / "src" / "abi.rs"
LOADER = CRATES / "car-platform" / "src" / "ui" / "core_dll.rs"
TRAY = CRATES / "car-tray" / "src"
WIRE = TRAY / "wire.rs"
MODEL = ref26.source("src/codex_auto_resume") / "ui" / "popup" / "model.py"
PARAMETER = {"*const u8", "usize", "*mut usize", "u32", "*mut u8"}
RESULT = {"*mut u8", "i32", None}

EXPORT = re.compile(r'#\[unsafe\(no_mangle\)\]\s*pub (?:unsafe )?extern "C" fn (\w+)\(([^)]*)\)(?:\s*->\s*([^{]+?))?\s*\{')


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def rust_list(text: str, name: str) -> list[str]:
    found = re.search(r"pub const %s: \[&str; \d+\] = \[(.*?)\];" % name, text, re.S)
    if not found:
        raise AssertionError("abi.rs has no %s" % name)
    return re.findall(r'"([^"]*)"', found.group(1))


def rust_names(text: str, enum: str) -> list[str]:
    """`<enum>::X => "word"`: the words of its `name()`, in order (the only arms of that shape)."""
    return re.findall(r'%s::\w+ => "([a-z_]+)"' % enum, text)


def rust_fields(text: str, enum: str, variant: str) -> list[str]:
    found = re.search(r'%s::%s(?: \| %s::\w+)* => &\[([^\]]*)\]' % (enum, variant, enum), text)
    if not found:
        raise AssertionError("abi.rs gives %s::%s no fields" % (enum, variant))
    return re.findall(r'"([^"]*)"', found.group(1))


def exports() -> dict[str, tuple[list[str], str | None]]:
    """abi.rs's six exports: name -> (the parameters' Rust types, the result's or None)."""
    table = {}
    for name, parameters, result in EXPORT.findall(read(ABI)):
        types = [part.split(":", 1)[1].strip() for part in parameters.split(",") if part.strip()]
        table[name] = (types, result.strip() if result else None)
    return table


class ExportTests(unittest.TestCase):
    def test_abi_rs_makes_the_six_of_its_table(self):
        table = exports()
        self.assertEqual(list(table), rust_list(read(ABI), "EXPORTS"))
        self.assertEqual(len(table), 6)
        for name, (parameters, result) in table.items():
            with self.subTest(name):
                self.assertTrue(set(parameters) <= set(PARAMETER), parameters)
                self.assertIn(result, RESULT)

    def test_native_imports_match_all_six_export_signatures(self):
        loader = read(LOADER)
        aliases = dict(re.findall(r'^type (\w+) = (unsafe extern "C" fn[^;]+);', loader, re.M))
        imports = re.findall(r'export!\(\s*"(\w+)",\s*(\w+|unsafe extern "C" fn\([^)]*\)(?: -> [^)\n]+)?)\s*\)', loader)
        self.assertEqual(len(imports), 6)
        self.assertEqual(loader.count("export!("), 6)
        signatures = {name: aliases.get(kind, kind) for name, kind in imports}
        expected = {}
        for name, (parameters, result) in exports().items():
            signature = 'unsafe extern "C" fn(' + ", ".join(parameters) + ")"
            expected[name] = signature + (" -> " + result if result else "")
        self.assertEqual(signatures, expected)
        self.assertIn('pub const DLL: &str = "car_core.dll";', loader)
        self.assertIn("pub const ABI: i32 = 1;", loader)
        self.assertIn("pub const ABI: i64 = 1;", read(ABI))

    def test_every_non_null_buffer_is_guarded_before_its_length_is_checked(self):
        loader = read(LOADER)
        take = loader.split("fn take(", 1)[1].split("fn request(", 1)[0]
        guard = take.index("let _reply = Reply(address, size, self.free)")
        self.assertLess(take.index("if address.is_null()"), guard)
        self.assertLess(guard, take.index("if size >"))
        self.assertIn("impl Drop for Reply", loader)
        self.assertEqual(loader.count("(self.2)(self.0, self.1)"), 1)
        for method in ("start", "bridge", "post"):
            self.assertIn("self.request(self.%s, request)" % method, loader)
        self.assertIn("self.take(|out| unsafe { (self.next)(millis, out) })", loader)


class SurfaceTests(unittest.TestCase):
    def test_the_event_names_are_abi_rs_names(self):
        wire = read(WIRE)
        deliver = wire.split("pub fn deliver(", 1)[1].split("\n}", 1)[0]
        events = re.findall(r'^\s*"(\w+)" =>', deliver, re.M)
        pair = re.search(r'kind @ \("(\w+)" \| "(\w+)"\) =>', deliver)
        self.assertIsNotNone(pair)
        events[4:4] = pair.groups()
        self.assertEqual(events, rust_names(read(ABI), "EventKind"))
        trait = wire.split("pub trait Surfaces {", 1)[1].split("\n}", 1)[0]
        for event in events[:-1]:
            method = "start" if event == "surfaces" else event
            self.assertIn("fn %s(" % method, trait)
            self.assertIn("ui.%s(" % method, deliver)

    def test_the_action_names_are_abi_rs_names(self):
        names = read(WIRE).split("let name = match self {", 1)[1].split("};", 1)[0]
        actions = re.findall(r'(?:=> |^\s*)"([a-z_]+)",?$', names, re.M)
        self.assertEqual(actions, rust_names(read(ABI), "ActionKind"))
        self.assertEqual(len(actions), 16)

    def test_the_popup_calls_are_control_calls(self):
        tree = ast.parse(read(MODEL))
        calls = next(ast.literal_eval(node.value) for node in tree.body if isinstance(node, ast.Assign)
                     and any(getattr(target, "id", None) == "CONTROL_CALLS" for target in node.targets))
        self.assertEqual(rust_list(read(ABI), "POPUP_CALLS"), list(calls))
        popup = read(WIRE).split("impl PopupCall {", 1)[1].split("\n}", 1)[0]
        self.assertEqual(rust_names(popup, "Self"), list(calls))

    def test_the_surfaces_snapshot_and_strings_fields_reach_the_tray(self):
        abi = read(ABI)
        self.assertEqual(rust_fields(abi, "EventKind", "Surfaces"),
                         ["icon", "strings", "settings", "edition", "demo", "locale", "letters"])
        self.assertEqual(rust_fields(abi, "EventKind", "Snapshot"), ["snapshot", "popup"])
        self.assertEqual(rust_fields(abi, "EventKind", "Strings"), ["strings", "locale", "letters"])
        wire = read(WIRE)
        self.assertIn('ui.snapshot(get(event, "snapshot"), get(event, "popup"))', wire)
        self.assertIn('ui.strings(event)', wire)
        self.assertIn('ui.start(event)', wire)
        icon = read(TRAY / "icon.rs")
        for key in ("icon", "strings", "settings", "edition", "locale", "letters"):
            self.assertRegex(icon, r'(?:text|get)\(e(?:vent)?, "%s"\)' % key)


if __name__ == "__main__":
    unittest.main()
