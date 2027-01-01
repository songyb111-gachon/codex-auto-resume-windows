"""What the stub core and the stand-in codex.exe of tests/test_native_install.py hand their words to.

`codex.exe` answers the two lists and accepts everything else, as the script's own stand-in does, and logs what it was
asked. A core goes on to tests/install_double.py. CAR_PROOF_CUT names one command, `setup:before` or `setup:after`: there
the call writes its process id to CAR_PROOF_MARK and waits to be ended with its installer.

Not a test module (no `test_` prefix), so discovery does not collect it.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))

import install_double  # noqa: E402


def codex(words: list) -> int:
    while words[:1] == ["-c"]:
        words = words[2:]
    said = " ".join(words)
    with open(os.environ["CAR_DOUBLE_CODEX_LOG"], "a", encoding="utf-8") as log:
        log.write(said + "\n")
    app = str(Path(os.environ["CODEX_AUTO_RESUME_PLUGIN_HOME"]) / "app")
    market = "codex-auto-resume-windows"
    if words[:3] == ["plugin", "list", "--json"]:
        print(json.dumps({"installed": [{"name": "codex-auto-resume", "marketplaceName": market, "source": {"path": app}}]}))
    elif words[:4] == ["plugin", "marketplace", "list", "--json"]:
        print(json.dumps({"marketplaces": [{"name": market, "root": app}]}))
    return 0


def stand_still(when: str) -> None:
    if os.environ.get("CAR_PROOF_CUT") != when:
        return
    mark = Path(os.environ["CAR_PROOF_MARK"])
    mark.with_suffix(".new").write_text(str(os.getpid()), encoding="ascii")
    os.replace(mark.with_suffix(".new"), mark)
    deadline = time.monotonic() + 300
    while time.monotonic() < deadline and not install_double.alone():
        time.sleep(0.2)
    sys.exit(1)


def main(words: list) -> int:
    program = Path(os.environ["CODEX_AUTO_RESUME_TEST_CORE_EXE"]).name.lower()
    if program == "codex.exe":
        return codex(words)
    name = words[0] if words else ""
    # A first start that fails or hangs is the new version's: the one that was there is asked the same before it.
    if name == "verify-home" and (Path(os.environ["CODEX_AUTO_RESUME_TEST_CORE_EXE"]).parents[1] / "old-only.txt").is_file():
        for fault in ("CAR_DOUBLE_FAIL", "CAR_PROOF_CUT"):
            os.environ.pop(fault, None)
    stand_still(name + ":before")
    # A setup that fails is the new version's: the one that is put back runs its own.
    if name == "setup" and (install_double.home_path() / "app" / "old-only.txt").is_file():
        os.environ.pop("CAR_DOUBLE_FAIL", None)
    if name == "prepare-change":
        # The double's own watcher and features have nothing to convert; what matters here is that it was asked.
        home = install_double.home_path()
        install_double.log("core", words, home=str(home), core=os.environ["CODEX_AUTO_RESUME_TEST_CORE_EXE"])
        code = 1 if install_double.fails("core", name) else 0
        if code == 0 and not install_double.stop_watcher("core", home):
            code = 1
    else:
        code = install_double.main(words)
    sys.stdout.flush()
    stand_still(name + ":after")
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
