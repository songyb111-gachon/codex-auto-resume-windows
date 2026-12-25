"""Seat proxy5j2: the test process's language variables, said with every request to advserve.

car-adv's surfaces resolve a page's `system` language (`_locale`) from the environment, as the reference's l10n reads
its own process's: `CODEX_AUTO_RESUME_LANG`, then (after the Windows user's languages) LC_ALL, LC_MESSAGES and LANG.
advserve is another process, started with the lane's environment, so a test that sets the override afterwards
(scripts/build/advanced_shots.py `read_answers`, the Korean pictures) would be answered in advserve's language. Each request
says the variables as the test has them now (`l10n_environ`, one line in pipe.py), and advserve hands them to car-adv's
test seam `surfaces::with_environ` for that request (examples/advserve ops_proxy5j2.rs `with_environ_of`).
"""
from __future__ import annotations

import os

NAMES = ("CODEX_AUTO_RESUME_LANG", "LC_ALL", "LC_MESSAGES", "LANG")


def l10n_environ() -> dict:
    """{name: value} of each language variable set in this process now."""
    return {name: os.environ[name] for name in NAMES if name in os.environ}
