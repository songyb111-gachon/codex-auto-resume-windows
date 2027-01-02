"""The Rust side's own past causes put back, each found by the general checks (v0.6.28, the fast check's part A).

Each cause that a 24-hour run or the app in use found in the Rust core, and one leak of each kind the tray's surfaces could
have (SURFACES), is put into a scratch copy of the sources, behind a
switch of its own (the variable CAR_PLANT), and the checks that repeat everything (src/rust/crates/car-harness/tests/repeat, both
editions') must fail and name it. The repository is never changed and the copy is deleted with its folder; the build goes to
a folder of its own that is kept, so a second run compiles only what changed.

    python -X utf8 tests/repeatcheck/repeatrust.py [--plant NAME ...] [--edition advanced] [--tray | --windows] [--target FOLDER]
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FLAGS = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
ASKED = '!std::env::var_os("CAR_PLANT").is_some_and(|plant| plant == "%s")'

STANDARD, ADVANCED = ("src/rust", "car-harness"), ("src/advanced/rust", "car-adv")
TRAY = ("src/rust", "car-tray")
DASHBOARD, SETUP = ("src/rust", "car-window"), ("src/rust", "car-installer")
PAGES = ("src/advanced/rust", "car-adv-window")
# Each cause: the workspace and test that meets it, what that run is told, the file, the text that is there once, what takes
# its place (%s is the question whether the fault is off), and what the check must say.
PLANTS = {
    # SQLite's default page cache of 2 MiB for the state, which fills as the state file grows.
    "state-cache": (STANDARD, "repeat_days", {"CAR_REPEAT_ONLY": "days", "CAR_REPEAT_DAYS": "2"},
                    "src/rust/crates/car-store/src/session.rs", '    cap_page_cache(&connection, "main")?;\n',
                    '    if %s {\n        cap_page_cache(&connection, "main")?;\n    }\n', r"WRONG: sqlite"),
    # The same for the advanced edition's own state, attached to the core's connection.
    "attached-cache": (ADVANCED, "repeat_days", {"CAR_REPEAT_ONLY": "days", "CAR_REPEAT_DAYS": "2"},
                       "src/rust/crates/car-store/src/ledger.rs", "        let _ = crate::session::cap_page_cache(connection, name);\n",
                       "        if %s {\n            let _ = crate::session::cap_page_cache(connection, name);\n        }\n",
                       r"WRONG: sqlite"),
    # The app server's lines, every one kept.
    "said": (STANDARD, "repeat_engine", {"CAR_REPEAT_ONLY": "event-app-server-says"},
             "src/rust/crates/car-codex/src/appserver/mod.rs", "    kept.drain(..extra);\n",
             "    if %s {\n        kept.drain(..extra);\n    }\n", r"kept: event-app-server-says.*car_codex::appserver::said"),
}
PAST = tuple(PLANTS)
# One of each kind of thing the watcher's host could keep, in its own surfaces (car-tray's tests/repeat_tray.rs): what an
# ordinary mistake in the code that lets it go would leave. Twice each and not a turn of the looks: a leak that is there is
# there in every one. As many at once as there are processors: each action is a process with a desktop of its own.
SURFACES = {
    # Rust's own blocks, named by the call that made them: the list of layered windows that never forgets one.
    "tray-block": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "tip", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/tray/layer.rs",
                   "        WINDOWS.with_borrow_mut(|all| all.retain(|v| v.hwnd != s.hwnd));\n",
                   "        if %s {\n            WINDOWS.with_borrow_mut(|all| all.retain(|v| v.hwnd != s.hwnd));\n        }\n",
                   r"KEPT blocks grew by.*?blocks, \d+ bytes by car_platform::ui::tray::layer::Layer::new"),
    "tray-window": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "card", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/tray/layer.rs",
                    "        let _ = unsafe { DestroyWindow(s.hwnd) };\n",
                    "        if %s {\n            let _ = unsafe { DestroyWindow(s.hwnd) };\n        }\n",
                    r"CodexAutoResumeCard's end did not come"),
    # A GDI object, and a USER one, for each frame of the icon, few enough that Windows still gives more.
    "tray-gdi": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "icon", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/taskbar.rs",
                 "        let _ = unsafe { DeleteObject(self.0.into()) };\n",
                 "        if %s {\n            let _ = unsafe { DeleteObject(self.0.into()) };\n        }\n", r"KEPT gdi grew by"),
    "tray-user": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "icon", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/taskbar.rs",
                  "        let _ = unsafe { DestroyIcon(self.0) };\n",
                  "        if %s {\n            let _ = unsafe { DestroyIcon(self.0) };\n        }\n", r"KEPT user grew by"),
    # The file the pump looks at before each question, never closed.
    "tray-handle": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "image"}, "src/rust/crates/car-platform/src/files.rs",
                    "    mapped::inspect(handle.raw(), None)\n",
                    "    let found = mapped::inspect(handle.raw(), None);\n    if !(%s) {\n        std::mem::forget(handle);\n    }\n    found\n",
                    r"KEPT handles grew by"),
    # A worker that has done its work and never ends.
    "tray-thread": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "card", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-tray/src/pump.rs",
                    "            this.bell.wake();\n        })\n",
                    "            this.bell.wake();\n            while !(%s) {\n                std::thread::park();\n            }\n        })\n",
                    r"KEPT threads grew by"),
    # An object of Windows' own (COM): a drawing factory with one reference too many.
    "tray-native": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "tip", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/mod.rs",
                    "        Ok(Drawing(Rc::new(Factories {\n",
                    "        if !(%s) {\n            std::mem::forget(d2d.clone());\n        }\n        Ok(Drawing(Rc::new(Factories {\n",
                    r"KEPT native grew by"),
    # Memory outside every heap, as large as a popup's picture.
    "tray-pages": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "tip", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/edge/layer.rs",
                   "        let mut bits = std::ptr::null_mut();\n",
                   "        if !(%s) {\n            use windows::Win32::System::Memory::{MEM_COMMIT, PAGE_READWRITE, VirtualAlloc};\n"
                   "            let _ = unsafe { VirtualAlloc(None, 1 << 20, MEM_COMMIT, PAGE_READWRITE) };\n        }\n"
                   "        let mut bits = std::ptr::null_mut();\n", r"KEPT outside grew by"),
    # A provider with one reference too many: what a screen reader was handed, and all it stands for, for good.
    "tray-reader": (TRAY, "repeat_tray", {"CAR_REPEAT_ONLY": "asked", "CAR_REPEAT_TIMES": "2"}, "src/rust/crates/car-platform/src/ui/access.rs",
                    "        let new: IRawElementProviderSimple = Provider::new(self, key).into();\n",
                    "        let new: IRawElementProviderSimple = Provider::new(self, key).into();\n"
                    "        if !(%s) {\n            std::mem::forget(new.clone());\n        }\n",
                    r"KEPT blocks grew by.*?blocks, \d+ bytes by car_platform::ui::access::"),
}
PLANTS.update(SURFACES)


def window(where: tuple, test: str, action: str, file: str, there: str, then: str, said: str, times: int = 2) -> tuple:
    return (where, test, {"CAR_REPEAT_ONLY": action, "CAR_REPEAT_TIMES": str(times)}, "src/rust/crates/" + file, there, then, said)


# The same for the Dashboard, the advanced edition's pages and the setup window (car-window's, car-adv-window's and
# car-installer's own checks).
WINDOWS = {
    # Every answer of the core's, kept: what a list of what was read would do that never forgets.
    "dash-block": window(DASHBOARD, "repeat_dashboard", "changed", "car-window/src/data.rs",
                         "                    self.apply(map, now, tail);\n",
                         "                    if !(%s) {\n                        std::mem::forget(map.clone());\n                    }\n"
                         "                    self.apply(map, now, tail);\n", r"KEPT blocks grew by"),
    # A dialog's window and all that is drawn in it.
    "dash-dialog": window(DASHBOARD, "repeat_dashboard", "dialogs", "car-window/src/app/dialogs.rs",
                          "        drop(kind);\n", "        if %s {\n            drop(kind);\n        } else {\n            std::mem::forget(kind);\n        }\n",
                          r"KEPT blocks grew by", 1),
    # What stands beside the window: a list that was put away and whose layer was not.
    "dash-layer": window(DASHBOARD, "repeat_dashboard", "shown", "car-window/src/app/floating.rs",
                         "        self.panes.truncate(count);\n",
                         "        for pane in self.panes.drain(count.min(self.panes.len())..) {\n            if !(%s) {\n"
                         "                std::mem::forget(pane);\n            }\n        }\n", r"its end did not come", 1),
    # The graphics device that was lost, with everything made on it.
    "dash-device": window(DASHBOARD, "repeat_dashboard", "device", "car-platform/src/ui/device.rs",
                          "                Graphics::lose(&self.drawing, self.driver, &held.graphics);\n            }\n",
                          "                Graphics::lose(&self.drawing, self.driver, &held.graphics);\n                if !(%s) {\n"
                          "                    std::mem::forget(held.graphics.clone());\n                }\n            }\n", r"KEPT (native|outside|handles|private) grew by"),
    # The helper's process, whose handle nobody closes.
    "dash-handle": window(DASHBOARD, "repeat_dashboard", "opened", "car-window/src/bridge/process.rs",
                          "        self.input = None;\n        if let Some(mut child)",
                          "        self.input = None;\n        if !(%s) {\n            std::mem::forget(self.child.take());\n        }\n"
                          "        if let Some(mut child)", r"KEPT handles grew by", 5),
    # The thread that reads a helper, still there once it has nobody to tell.
    "dash-thread": window(DASHBOARD, "repeat_dashboard", "opened", "car-window/src/bridge/process.rs",
                          "                lines.post(Err(Error::Lost));\n            })\n",
                          "                lines.post(Err(Error::Lost));\n                while !(%s) {\n                    std::thread::park();\n"
                          "                }\n            })\n", r"KEPT threads grew by", 5),
    # The picture of a window that is laid over the screen: a GDI bitmap for each.
    "dash-gdi": window(DASHBOARD, "repeat_dashboard", "shown", "car-platform/src/ui/edge/layer.rs",
                       "            let _ = DeleteObject(self.bitmap.into());\n",
                       "            if %s {\n                let _ = DeleteObject(self.bitmap.into());\n            }\n", r"KEPT gdi grew by", 1),
    # What a setup window was asked to do, kept by each; and the icon each shows, a USER object of Windows'.
    "setup-block": window(SETUP, "repeat_setup", "cancelled", "car-installer/src/live.rs",
                          "            Effect::Start => self.start(n.flow()),\n",
                          "            Effect::Start => {\n                if !(%s) {\n                    std::mem::forget(n.flow());\n                }\n"
                          "                self.start(n.flow())\n            }\n", r"KEPT blocks grew by"),
    "setup-user": window(SETUP, "repeat_setup", "cancelled", "car-platform/src/ui/taskbar.rs",
                         "        let _ = unsafe { DestroyIcon(self.0) };\n",
                         "        if %s {\n            let _ = unsafe { DestroyIcon(self.0) };\n        }\n", r"KEPT user grew by"),
    # A number for each time the list of the advanced edition's features is read, as each is chosen.
    "adv-block": (PAGES, "repeat_advanced", {"CAR_REPEAT_ONLY": "features", "CAR_REPEAT_TIMES": "1"},
                  "src/advanced/rust/crates/car-adv-window/src/model.rs",
                  "        self.list = if yes(&result, \"done\")",
                  "        if !(%s) {\n            std::hint::black_box(Box::leak(Box::new(result.len())));\n        }\n        self.list = if yes(&result, \"done\")",
                  r"KEPT blocks grew by"),
}
PLANTS.update(WINDOWS)


class CheckError(RuntimeError):
    pass


def copied(folder: Path) -> Path:
    """The tracked sources and what is new beside them, without any build's folder."""
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT, capture_output=True,
                            check=True, creationflags=FLAGS).stdout.decode("utf-8").split("\0")
    tree = folder / "tree"
    for name in listed:
        if name and (ROOT / name).is_file() and (name.endswith(".ico") or not name.startswith(("docs/", "assets/", ".github/"))):
            (tree / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, tree / name)
    return tree


def put_back(tree: Path) -> None:
    for name, (_where, _test, _told, file, there, then, _said) in PLANTS.items():
        text = (tree / file).read_text(encoding="utf-8")
        if text.count(there) != 1:
            raise CheckError("%s: its place in %s is there %d times, not once" % (name, file, text.count(there)))
        (tree / file).write_text(text.replace(there, then % (ASKED % name)), encoding="utf-8", newline="\n")


def run(tree: Path, target: Path, name: str, plant: bool = True) -> tuple:
    """(what the check said, the seconds it took, whether it failed): the cause `name` met by its check, or the same run without it."""
    (workspace, crate), test, told, *_ = PLANTS[name]
    environ = dict(os.environ, CARGO_PROFILE_TEST_OPT_LEVEL="2", CARGO_TARGET_DIR=str(target / workspace.replace("/", "-")), **told)
    environ.pop("CAR_PLANT", None)
    if plant:
        environ["CAR_PLANT"] = name
    built = subprocess.run(["cargo", "test", "--locked", "-p", crate, "--test", test, "--no-run"], cwd=tree / workspace, env=environ,
                           capture_output=True, encoding="utf-8", errors="replace", creationflags=FLAGS)
    if built.returncode != 0:
        raise CheckError(built.stderr[-4000:])
    began = time.monotonic()
    done = subprocess.run(["cargo", "test", "--locked", "-p", crate, "--test", test, "--", "--nocapture"], cwd=tree / workspace,
                          env=environ, capture_output=True, encoding="utf-8", errors="replace", creationflags=FLAGS)
    return done.stdout + done.stderr, time.monotonic() - began, done.returncode != 0


def check(names, target: Path) -> list[str]:
    wrong = []
    with tempfile.TemporaryDirectory(prefix="car-repeatrust-") as folder:
        tree = copied(Path(folder))
        put_back(tree)
        def one(name: str) -> None:
            said, seconds, failed = run(tree, target, name)
            found = re.search(PLANTS[name][6], said, re.S)
            line = said[found.start():].split("\n", 1)[0][:300] if found else ""
            print("%-15s %s in %.0f s: %s" % (name, "caught" if failed and found else "NOT CAUGHT", seconds, line), flush=True)
            if not (failed and found):
                wrong.append("%s was put back and not found:\n%s" % (name, said[-3000:]))
        with ThreadPoolExecutor(min(os.cpu_count() or 1, 4) if not any(name in PAST for name in names) else 1) as several:
            list(several.map(one, names))
    return wrong


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--plant", action="append", choices=tuple(PLANTS))
    parser.add_argument("--edition", choices=("standard", "advanced"), help="the causes that edition's checks meet")
    parser.add_argument("--tray", action="store_true", help="the leaks of the tray's surfaces, and not the past causes")
    parser.add_argument("--windows", action="store_true", help="the leaks of the Dashboard and the setup window, or of the edition's pages")
    parser.add_argument("--target", type=Path, default=ROOT / "src" / "rust" / "target" / "repeatrust", help="the build's own folder")
    options = parser.parse_args(argv)
    kind = SURFACES if options.tray else WINDOWS if options.windows else PAST
    named = options.plant or [name for name in kind if options.tray or options.edition is None
                              or PLANTS[name][0][0].startswith("src/advanced") == (options.edition == "advanced")]
    # Not resolved: a target folder reached through a junction (this PC's is on another drive) stays inside the tree, where
    # the advanced edition finds its words from its program's path (car_adv::product::project_root).
    wrong = check(named, options.target.absolute())
    print("\n\n".join(wrong) if wrong else "every past cause put back was found")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
