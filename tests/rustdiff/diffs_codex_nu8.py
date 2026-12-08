"""Seat nu-c (v0.6.27 beta; NO-UPKEEP-PLAN NU8; DECISIONS.md "The no-upkeep plan's questions" Q8): an engine signed by
the same signer as the installed Codex app package's main is official, beside the exact "OpenAI OpCo, LLC" (#58).

The reference (v0.6.26, `codex/pairing.py` `official_engine`) knows one signer, compared exactly; car-codex adds one
answer, `package_signer`, where the signer is someone else but is exactly the signer of `<package>\\app\\ChatGPT.exe` of
a package of the Codex app's family (`package_roots`), a package path as written and as resolved. Everything else is the
reference's: these cases hold every other answer EQUAL and the new one as the named intended difference
`NU8-package-signer` (intended.json), through `intended.held` op by op.

* PackageSignerDiff.test_official_engine - `official_engine` over worlds of every kind beside the one that differs: the
  exact name, another signer, no package, the package manager refusing, a main that is not there, unsigned, untrusted,
  of another publisher, outside WindowsApps, two packages, empty, unicode and huge names, the engine in the official
  folder, the engine's own refusal; and the cache over a package removed and installed again and the minute of a
  main's passing refusal.
* PackageSignerDiff.test_engine_checks - the backend's E1 (`engine_checks`, `compatible`, `state`) on a `car-fake-codex`
  copy outside the official folder, signed by a renamed signer, with the app's main signed the same (official: the
  version and the queue flags are then asked, as for an engine of OpenAI's name) and signed by another (refused before
  either is asked, as in v0.6.26).

Every world is the case's own: the WindowsApps folder is under the scratch folder (the world's ProgramW6432), the package
folders are the world's `packages`, every signer the world's `signers`. No process or signature of this machine is read;
the only process started is the fake engine, with no window.
"""
from __future__ import annotations

import json
import os
from pathlib import Path

from rustdiff import intended
from rustdiff.appserverdiff import AppBase, Fake, facts, op, own_cwd

RECORD: list[str] = []
PUBLISHER = "2p2nqsd0c76g0"
OPENAI = "OpenAI OpCo, LLC"
RENAMED = "OpenAI, L.L.C."
HELP = "Usage: codex queue [OPTIONS]\n\n  --thread <ID>     the conversation\n  --message <TEXT>  what to send\n"
INIT = [{"result": {"codexHome": "{home}", "platformOs": "windows", "userAgent": "codex_cli_rs/0.171.0"}}]


def fake_script() -> dict:
    return {"version": {"stdout": "codex-cli 0.171.0\n", "code": 0}, "help": {"stdout": HELP, "code": 0},
            "queue": {"stdout": "Queued.\n", "code": 0}, "server": {"answers": {"initialize": [INIT]}}}


def stamped(_operation, answer):
    """A file's stamp (its size and modification time, which the case's own files have afresh on each run) as
    `<stamp>`: what is compared is whether the backend holds one."""
    if isinstance(answer, dict):
        return {key: ("<stamp>" if key == "signature" and isinstance(value, list) else stamped(None, value))
                for key, value in answer.items()}
    if isinstance(answer, list):
        return [stamped(None, value) for value in answer]
    return answer


class Place:
    """A case's folders: LOCALAPPDATA, ProgramW6432 with its WindowsApps, a package folder with its main, an engine."""

    def __init__(self, root: Path):
        self.root = root
        self.local = root / "local"
        self.program_files = root / "pf"
        self.apps = self.program_files / "WindowsApps"
        self.package = self.folder("26.1200.1.0")
        self.main = self.write(self.package / "app" / "ChatGPT.exe", b"main")
        self.engine = self.write(root / "elsewhere" / "codex.exe", b"engine")
        self.env = {"LOCALAPPDATA": str(self.local), "ProgramW6432": str(self.program_files),
                    "USERPROFILE": str(root / "profile")}

    def folder(self, version, arch="x64", publisher=PUBLISHER) -> Path:
        return self.apps / ("OpenAI.Codex_%s_%s__%s" % (version, arch, publisher))

    @staticmethod
    def write(path: Path, data: bytes) -> Path:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def world(self, signers: dict, packages=None) -> dict:
        return {"env": dict(self.env), "clock": 1000.0, "pid": 4242,
                "packages": [str(self.package)] if packages is None else packages,
                "signers": {str(path).lower(): answer for path, answer in signers.items()}}


class PackageSignerDiff(AppBase):
    maxDiff = None

    def setUp(self):
        super().setUp()
        self.number = 0

    def place(self) -> Place:
        self.number += 1
        root = (self.scratch / ("case-%d" % self.number))
        root.mkdir(parents=True)
        return Place(root.resolve())

    def unplaced(self, value):
        """`value` with the scratch folder, as JSON writes it, written `<scratch>` (each run has its own)."""
        text = json.dumps(value, ensure_ascii=False)
        for form in {str(self.scratch), str(self.scratch.resolve())}:
            text = text.replace(json.dumps(form, ensure_ascii=False)[1:-1], "<scratch>")
        return json.loads(text)

    def held_cases(self, cases: list, labels: list, compare=None, fakes=None) -> dict:
        """Every case through both sides, and every op's two answers through `intended.held` as `<label> #<op> <name>`;
        with `fakes`, what each fake engine was asked is held too, as `<label> asked`. The verdicts by name."""
        expected = self.reference_answers(cases)
        asked_reference = [own_cwd(fake.taken(), self.reference_cwd) if fake else None
                           for fake in (fakes or [None] * len(cases))]
        actual = self.rust_answers(cases)
        asked_rust = [own_cwd(fake.taken(), os.getcwd()) if fake else None for fake in (fakes or [None] * len(cases))]
        self.assertEqual(len(expected), len(actual))
        expected, actual, asked_reference, asked_rust = (self.unplaced(each) for each in (
            expected, actual, asked_reference, asked_rust))
        verdicts = {}
        for want, got, case, label in zip(expected, actual, cases, labels):
            self.assertEqual(len(want["results"]), len(got["results"]), label)
            for index, (theirs, mine) in enumerate(zip(want["results"], got["results"])):
                operation = case["ops"][index]
                if compare is not None:
                    theirs, mine = compare(operation, theirs), compare(operation, mine)
                name = "%s #%d %s" % (label, index, operation["op"])
                verdicts[name] = intended.held(self, name, theirs, mine)
        for theirs, mine, label in zip(asked_reference, asked_rust, labels):
            if theirs is not None:
                name = "%s asked" % label
                verdicts[name] = intended.held(self, name, theirs, mine)
        return verdicts

    def test_official_engine(self):
        cases, labels = [], []

        def add(label, world, ops):
            cases.append({"world": world, "ops": ops})
            labels.append(label)

        def asks(place, times=1):
            return [op("official_engine", str(place.engine)) for _ in range(times)]

        # The exact name: as in v0.6.26, whatever the main says.
        for main in (OPENAI, RENAMED, None):
            each = self.place()
            add("exact name, main %s" % main, each.world({each.engine: OPENAI, **({each.main: main} if main else {})}),
                asks(each, 2))
        # The one that differs: a renamed signer, the main signed the same.
        each = self.place()
        add("renamed, main the same", each.world({each.engine: RENAMED, each.main: RENAMED}), asks(each, 2))
        each = self.place()
        add("unicode, main the same", each.world({each.engine: "OpenAI ÖpCo — 測試",
                                                  each.main: "OpenAI ÖpCo — 測試"}), asks(each))
        each = self.place()
        add("huge, main the same", each.world({each.engine: "O" * 10000, each.main: "O" * 10000}), asks(each))
        each = self.place()
        add("the exact name in lower case, main the same",
            each.world({each.engine: OPENAI.lower(), each.main: OPENAI.lower()}), asks(each))
        # Equal to v0.6.26: everything that is not that.
        each = self.place()
        add("renamed, main another", each.world({each.engine: RENAMED, each.main: "Someone Else"}), asks(each, 2))
        for near in (RENAMED.lower(), RENAMED + " ", RENAMED[:-1]):
            each = self.place()
            add("renamed, main near %r" % near, each.world({each.engine: RENAMED, each.main: near}), asks(each))
        each = self.place()
        add("renamed, no package", each.world({each.engine: RENAMED, each.main: RENAMED}, packages=[]), asks(each))
        for refusal in ("package_query_failed", "OSError"):
            each = self.place()
            add("renamed, packages raise %s" % refusal,
                each.world({each.engine: RENAMED, each.main: RENAMED}, packages={"raise": refusal}), asks(each))
        each = self.place()
        each.main.unlink()
        add("renamed, main not there", each.world({each.engine: RENAMED, each.main: RENAMED}), asks(each))
        each = self.place()
        add("renamed, main unsigned", each.world({each.engine: RENAMED}), asks(each))
        for refused in ({"raise": "signature_untrusted"}, {"raise": "signature_unreadable"}, {"other": True}):
            each = self.place()
            add("renamed, main %s" % json.dumps(refused), each.world({each.engine: RENAMED, each.main: refused}),
                asks(each))
        each = self.place()
        add("empty, main empty", each.world({each.engine: "", each.main: ""}), asks(each))
        for refused in ({"raise": "unsigned"}, {"raise": "signature_untrusted"}, {"other": True}):
            each = self.place()
            add("engine %s, main renamed" % json.dumps(refused),
                each.world({each.engine: refused, each.main: RENAMED}), asks(each))
        for label, folder in (("another publisher", ("26.1200.1.0", "x64", "0000000000000")),
                              ("no version", ("", "x64", PUBLISHER)), ("ia64", ("26.1200.1.0", "ia64", PUBLISHER))):
            each = self.place()
            other = each.folder(*folder)
            main = each.write(other / "app" / "ChatGPT.exe", b"main")
            add("renamed, main of %s" % label,
                each.world({each.engine: RENAMED, main: RENAMED}, packages=[str(other)]), asks(each))
        each = self.place()
        outside = each.root / "outside" / ("OpenAI.Codex_26.1200.1.0_x64__%s" % PUBLISHER)
        main = each.write(outside / "app" / "ChatGPT.exe", b"main")
        add("renamed, main outside WindowsApps",
            each.world({each.engine: RENAMED, main: RENAMED}, packages=[str(outside)]), asks(each))
        each = self.place()
        bin_engine = each.write(each.local / "OpenAI" / "Codex" / "bin" / "abcd" / "codex.exe", b"engine")
        add("renamed engine in the official folder", each.world({bin_engine: RENAMED, each.main: "Someone Else"}),
            [op("official_engine", str(bin_engine))])
        # Seat nufix (REVIEW-nu NUR-N1, NUR-N2): only the app's own Store package, and only the whole same signer - each
        # refused here exactly as v0.6.26 refuses every renamed signer (the reference reads neither key).
        for label, record in (("registered in developer mode or sideloaded", {"name": "OpenAI.Codex", "from_store": False}),
                              ("another app's name", {"name": "OpenAI.CodexHelper", "from_store": True})):
            each = self.place()
            world = each.world({each.engine: RENAMED, each.main: RENAMED})
            world["package_records"] = [dict(record, root=str(each.package))]
            add("renamed, main the same, the package %s" % label, world, asks(each))
        each = self.place()
        world = each.world({each.engine: RENAMED, each.main: RENAMED})
        world["identities"] = {str(each.engine).lower(): "subject:%s/chain:Another CA/Another Root" % RENAMED,
                               str(each.main).lower(): "subject:%s/chain:The CA/The Root" % RENAMED}
        add("renamed, main the same name through another chain", world, asks(each))
        each = self.place()
        world = each.world({each.engine: RENAMED, each.main: RENAMED})
        world["identities"] = {str(each.engine).lower(): "O=Elsewhere, CN=%s/chain" % RENAMED,
                               str(each.main).lower(): "O=OpenAI, CN=%s/chain" % RENAMED}
        add("renamed, main the same common name, another subject", world, asks(each))
        # Two packages (an update leaves the old one a while): the newer main signed the same.
        each = self.place()
        old = each.folder("26.1100.1.0", "arm64")
        old_main = each.write(old / "app" / "ChatGPT.exe", b"old main")
        add("renamed, two packages", each.world({each.engine: RENAMED, old_main: "Someone Else", each.main: RENAMED},
                                                packages=[str(old), str(each.package)]), asks(each))
        # The cache: the app removed and installed again, the engine kept with its file.
        each = self.place()
        world = each.world({each.engine: RENAMED, each.main: RENAMED})
        add("renamed, the app removed and installed again", world,
            asks(each) + [op("world", {"packages": []})] + asks(each)
            + [op("world", {"packages": [str(each.package)]})] + asks(each))
        # The minute of a main's passing refusal.
        each = self.place()
        add("renamed, main unreadable then signed", each.world({each.engine: RENAMED,
                                                                each.main: {"raise": "signature_unreadable"}}),
            asks(each) + [op("world", {"signers": {str(each.engine).lower(): RENAMED, str(each.main).lower(): RENAMED}}),
                          op("advance", 30)] + asks(each) + [op("advance", 31)] + asks(each))
        verdicts = self.held_cases(cases, labels)
        RECORD.append("nu8: official_engine over %d worlds, %d ops: %d EQUAL, %d INTENDED" % (
            len(cases), len(verdicts), sum(v == "EQUAL" for v in verdicts.values()),
            sum(v == "INTENDED" for v in verdicts.values())))
        self.assertIn("INTENDED", verdicts.values())

    def test_engine_checks(self):
        found = facts()
        cases, labels, fakes = [], [], []
        for label, main_signer in (("renamed engine, main the same", RENAMED),
                                   ("renamed engine, main another", "Someone Else"),
                                   ("renamed engine, no main signature", None)):
            each = self.place()
            home = each.root / "codex-home"
            home.mkdir()
            fake = Fake(each.local, fake_script())
            moved = each.root / "elsewhere" / "codex.exe"
            moved.unlink()
            fake.exe.replace(moved)
            (fake.folder / "fake.json").replace(moved.parent / "fake.json")
            fake.folder, fake.exe = moved.parent, moved
            signers = {moved: RENAMED, **({each.main: main_signer} if main_signer else {})}
            ops = [op("backend.new", str(home), str(moved), False, found["version"], found["bundled"]),
                   op("backend.engine_checks"), op("backend.engine_checks"), op("backend.compatible"),
                   op("backend.state")]
            cases.append({"world": each.world(signers), "ops": ops})
            labels.append(label)
            fakes.append(fake)
        verdicts = self.held_cases(cases, labels, compare=stamped, fakes=fakes)
        RECORD.append("nu8: engine checks over %d fake engines: %d EQUAL, %d INTENDED" % (
            len(cases), sum(v == "EQUAL" for v in verdicts.values()), sum(v == "INTENDED" for v in verdicts.values())))
        self.assertIn("INTENDED", verdicts.values())
