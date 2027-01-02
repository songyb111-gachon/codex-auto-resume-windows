"""The catalogs shipped by this checkout, read with the published parser."""
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import patch

from codex_auto_resume import l10n

DIRECTORY = Path(__file__).resolve().parents[1] / "src/codex_auto_resume/locales"


def read(locale):
    """Read the actual file so an English fallback cannot mask a missing translation."""
    return l10n.read_catalog(DIRECTORY / ("%s.json" % locale))


@contextmanager
def installed():
    """Use current words for a surface test without changing any reference comparison."""
    with patch.object(l10n, "DIRECTORY", DIRECTORY), patch.object(l10n, "_CACHE", {}):
        yield


def wire(name, text):
    """Only the four replies reworded in 838bbae96, with their exact reference counts."""
    control = DIRECTORY.parents[1] / "rust/crates/car-control/src"
    switched = "automatic recovery is off for this conversation; switch it on for this recovery to run"
    stopped = "the watcher is not running, so usage was not checked; it waits for the reset Codex gave"
    if name == "mcp/tools-list.json":
        source = control / "mcp/tools.rs"
        old = "Reset every setting to its recommended value. Pending recoveries are not affected."
        new = "Restore the recommended settings. Your saved message and pending recoveries are kept."
        count = 1
    elif name in ("bridge/reset-budget.json", "bridge/retry-now.json", "mcp/reset_recovery_budget.json"):
        source = control / "actions.rs"
        old = stopped if name == "bridge/retry-now.json" else switched
        new = old + "; every safety check still applies"
        count = 2 if name == "mcp/reset_recovery_budget.json" else 1
    else:
        return text
    if text.count(old) != count or '"' + new + '"' not in source.read_text(encoding="utf-8"):
        raise AssertionError("The published or native wording changed for " + name)
    return text.replace(old, new)
