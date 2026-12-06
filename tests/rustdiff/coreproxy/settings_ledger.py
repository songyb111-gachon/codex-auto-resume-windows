"""Seat coreproxy-settings' record beside ledger.py: the test ids that pass on the reference lane and not on the Rust lane
(DIFFERS, each with its reason: "limit" of the proxy or "differ" in the Rust core), and the mutation kills (KILLS, each
forwarded function with the test ids its fault killed). ledger.py merges DIFFERS into its own; test_core_ledger_settings.py
holds both against the tree.
"""
from __future__ import annotations

DIFFERS: dict = {}
KILLS: dict = {}
