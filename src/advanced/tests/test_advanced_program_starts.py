r"""Every place of the advanced crates that starts a program, each with its reason (issue #80): tests/test_program_starts.py says
what the list is for, and tests/startscan.py which marks it reads. The standard edition's own starts are listed there."""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

_TESTS = str(Path(__file__).resolve().parents[3] / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import startscan  # noqa: E402
from rustscan import ROOT, Tree  # noqa: E402

RUST = {
    "car-adv capabilities/codexstart.rs StartWithCodex::new": (
        "wmi", "where it is switched on: the watcher is started when Codex starts, outside the job Codex ends its children with"),
    "car-adv product/measuring.rs SystemRoleHands::create": (
        "wmi", "a measurement a person starts by hand: the heartbeat that must outlive that job"),
    "car-adv product/measuring.rs SystemChain::spawn": ("", "the same measurement's helper, from the installation"),
    "car-adv product/measuring.rs run_engine": ("", "Codex says its version and its commands to a measurement"),
    "car-adv engine/updatecheck.rs run_check_with": (
        "powershell", "where it is switched on, once a week and with nobody clicking: the line of bootstrap.ps1 -CheckOnly, which asks GitHub"),
    "car-adv engine/updatecheck.rs SystemHands::start": ("", "runs the line of run_check_with and waits for it"),
    "car-adv engine/anchor.rs start_request": ("", "Codex answers one short request, which starts the five-hour window early"),
    "car-adv-codex autocheck/engine_run.rs run_child": ("", "Codex checks a new version of itself, once for each version"),
    "car-adv-codex codex/session.rs Session::start": ("", "Codex's own app server, for as long as a session needs it"),
    "car-adv-codex codex/cloud_list.rs open": ("", "Codex lists the Cloud tasks, in a console nobody sees"),
    "car-adv-codex codex/cloud_exec.rs send": ("", "Codex sends one message to a Cloud task"),
    "car-adv-control report/github.rs ProcessRunner::run": ("", "GitHub's own program gh sends a compatibility report, at a click"),
    "car-adv-courier courier/launch.rs request": ("", "the installed core as the courier of the chat page, at most once a minute"),
    "car-adv-bin hook_launcher.rs spawn_for": ("", "the hook program starts the core beside it when Codex calls the hook"),
}


class StartsTests(unittest.TestCase):
    maxDiff = None

    def test_every_start_of_the_programs_is_on_the_list(self):
        self.assertEqual(startscan.differences(startscan.rust_starts(Tree(ROOT), "advanced"), RUST), [])


if __name__ == "__main__":
    unittest.main()
