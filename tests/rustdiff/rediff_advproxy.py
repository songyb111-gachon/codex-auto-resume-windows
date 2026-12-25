"""Re-diff the advanced proxy (seat S7.2a3, maintainer Q3 (c)) against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_advproxy.py --reference v0.6.26 [--build]

Says which advanced test files and forwarded modules differ between v0.6.26 (what the proxy was proved against) and the
tag, then runs every file of the per-file table's GREEN (advproxy/ledger.py) on both lanes again - the advanced lane's
Python and the same files with CODEX_AR_CORE=rust, test by test, each having to reach advserve - with `--build`
building advserve's release first. Exit 0 only when every GREEN file is green again.
"""
from __future__ import annotations

import argparse
import importlib.util
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
SCOPE = ["src/advanced/tests", "src/advanced/src/codex_auto_resume_advanced/runtime.py",
         "src/advanced/src/codex_auto_resume_advanced/plug.py", "src/advanced/src/codex_auto_resume_advanced/arming.py",
         "src/advanced/src/codex_auto_resume_advanced/state", "src/advanced/src/codex_auto_resume_advanced/registry.py",
         # proxy2 part 2: the codes whose worlds advserve asks, and the catalogs forwarded
         "src/advanced/src/codex_auto_resume_advanced/statement.py",
         # proxy3: P11's ledger, the two codes S7.3a2 made and core's `pwsh` they reach, the credits' readings
         "src/advanced/src/codex_auto_resume_advanced/ledger.py",
         "src/advanced/src/codex_auto_resume_advanced/control/codexstart.py",
         "src/advanced/src/codex_auto_resume_advanced/control/opencodex.py",
         "src/advanced/src/codex_auto_resume_advanced/codex/credits.py",
         "src/codex_auto_resume/pwsh.py", "src/codex_auto_resume/store/ledger.py",
         "src/codex_auto_resume/store/plugclaims.py",
         # proxy5j: the Stop hook's code, whose gate a test calls (once_more's is below)
         "src/advanced/src/codex_auto_resume_advanced/engine/hookclaims.py",
         # proxy5j2: core's pre-send look a test replaces and its two callers, what the hook's claim asks of core
         "src/codex_auto_resume/engine/delivery.py", "src/codex_auto_resume/engine/dispatch.py",
         "src/codex_auto_resume/engine/routes.py", "src/codex_auto_resume/quiet.py", "src/codex_auto_resume/managed.py",
         "src/codex_auto_resume/control/policy.py",
         # proxy4b: the module functions forwarded (proxy4b_cards.py) and core's pairing they ask
         "src/advanced/src/codex_auto_resume_advanced/codex/swap.py", "src/advanced/src/codex_auto_resume_advanced/images.py",
         "src/advanced/src/codex_auto_resume_advanced/control/chat.py",
         "src/advanced/src/codex_auto_resume_advanced/control/earlycheck.py",
         "src/advanced/src/codex_auto_resume_advanced/control/sendnow.py", "src/codex_auto_resume/codex/pairing.py",
         # proxy4b2: the asked Codex home, measure.run's hands and the class-level state faults
         "src/advanced/src/codex_auto_resume_advanced/codex/inuse.py", "src/codex_auto_resume/config.py",
         "src/advanced/src/codex_auto_resume_advanced/measure.py", "src/advanced/src/codex_auto_resume_advanced/evidence.py",
         "src/advanced/src/codex_auto_resume_advanced/codex/protocol.py",
         "src/advanced/src/codex_auto_resume_advanced/watchlog.py", "src/advanced/src/codex_auto_resume_advanced/control/follow.py",
         "src/codex_auto_resume/windows.py", "src/codex_auto_resume/win/inventory.py",
         # seat proxy4b3: Roles forwarded
         "src/advanced/src/codex_auto_resume_advanced/courier/resident.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/address.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/http.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/channels.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/launch.py", "src/advanced/src/codex_auto_resume_advanced/courier/feed.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/feed.py",
         # seat proxy5b: the card, keep, the outbox, the courier's round and the credentials' error
         "src/advanced/src/codex_auto_resume_advanced/control/courier.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/keep.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/outbox.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/__main__.py",
         "src/advanced/src/codex_auto_resume_advanced/credentials.py",
         # seat proxy5b2: the resident's code and its cards, push_notices
         "src/advanced/src/codex_auto_resume_advanced/engine/remote.py",
         "src/advanced/src/codex_auto_resume_advanced/control/remote.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/push.py",
         # seat proxy5b4: the Telegram poller, the loopback API and its page (credentials.py is proxy5b's above)
         "src/advanced/src/codex_auto_resume_advanced/courier/telegram.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/api.py",
         "src/advanced/src/codex_auto_resume_advanced/courier/page.py",
         # seat proxy5f: the reset cards the matrix calls by name, the catalogs' reader (the arm's cost)
         "src/advanced/src/codex_auto_resume_advanced/control/resets.py", "src/codex_auto_resume/l10n.py",
         # seat proxy5k: fleet_view - the module and its card, and core's statusfile its documents are checked by
         "src/advanced/src/codex_auto_resume_advanced/engine/fleet.py",
         "src/advanced/src/codex_auto_resume_advanced/control/fleet.py", "src/codex_auto_resume/statusfile.py",
         # proxy4a: the codes a test makes itself, the pure rules forwarded, window_anchor's world, the usage stop's ipc
         "src/advanced/src/codex_auto_resume_advanced/codex/ipc.py", "src/codex_auto_resume/codex/transport.py"] + [
         "src/advanced/src/codex_auto_resume_advanced/engine/%s.py" % name for name in (
             "usage", "usagestop", "resetmessage", "credits", "emptyreply", "subagent", "goal", "promptqueue",
             "markerfree", "capacity", "admitted", "oncemore", "earlyreset", "anchor", "resetwatch", "chat",
             # proxy4a2: the codes a test makes, the pure rules, keep_going's looks, the reset message's rows
             "sessions", "parallel", "foropen", "keepgoing", "analytics", "wrapwords", "continued")] + [
         # proxy4a2: the codex layer's reads forwarded and the told registry
         "src/advanced/src/codex_auto_resume_advanced/codex/%s.py" % name for name in ("turns", "lineage", "inuse")] + [
         "src/codex_auto_resume/codex/history.py"] + [
         # seat proxy5d: the S7.2c modules forwarded (proxy5d_*.py) and what their tests stand on
         "src/advanced/src/codex_auto_resume_advanced/%s.py" % name for name in (
             "compatdata", "autocheck", "codex/sessions", "codex/conversation", "codex/threads", "codex/wmi_escape")] + [
         "src/advanced/tests/fakeipc.py", "src/codex_auto_resume/compat/model.py",
         # seat proxy5d2: the bridge's measurement commands, the probe's engine, headless' restore
         "src/advanced/src/codex_auto_resume_advanced/surfaces.py", "src/advanced/src/codex_auto_resume_advanced/codex/headless.py",
         # seat proxy5e: the report's reader, file and gh, the Stop hook, and core's ownreport they read through
         "src/advanced/src/codex_auto_resume_advanced/report", "src/advanced/src/codex_auto_resume_advanced/hook",
         "src/advanced/src/codex_auto_resume_advanced/control/hookplugin.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/hookclaims.py", "src/codex_auto_resume/ownreport",
         # proxy5f3: steer_send (its code, the request, its rows) and the surfaces readers rows patches
         "src/advanced/src/codex_auto_resume_advanced/engine/steer.py",
         "src/advanced/src/codex_auto_resume_advanced/control/steer.py",
         # seat proxy5g: the four codes withheld before, their Windows calls, and core's what their hands reach
         "src/advanced/src/codex_auto_resume_advanced/engine/wake.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/updatecheck.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/supervise.py",
         "src/advanced/src/codex_auto_resume_advanced/win/waketimer.py",
         "src/advanced/src/codex_auto_resume_advanced/win/stopflag.py",
         "src/advanced/src/codex_auto_resume_advanced/codex/tokens.py",
         "scripts/watcher_launcher.py", "src/codex_auto_resume/logbook.py",
         # seat proxy5h2: P12's pool the engine proxy's workers send through (diffs_engine_pool.py)
         "src/codex_auto_resume/engine/launches.py", "src/codex_auto_resume/engine/delivery.py",
         "src/codex_auto_resume/engine/dispatch.py",
         # seat proxy5i: the retry settings and the held settings, open_to_send's world, the steer's constants
         "src/advanced/src/codex_auto_resume_advanced/engine/retries.py",
         "src/advanced/src/codex_auto_resume_advanced/codex/headless.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/opentarget.py",
         "src/advanced/src/codex_auto_resume_advanced/engine/steer.py"]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--build", action="store_true")
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", BASE, args.reference, "--", *SCOPE], cwd=ROOT,
                             capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("proxy scope changed from %s to %s:\n%s" % (BASE, args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    if args.build:
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "car-adv", "--example", "advserve"],
                       cwd=str(ROOT / "src" / "advanced" / "rust"), check=True, creationflags=NO_WINDOW)
        # proxy5j2: core's engine proxy too - a GREEN file's test sets its own pre-send look on core's engine
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "car-harness"],
                       cwd=str(ROOT / "src" / "rust"), check=True, creationflags=NO_WINDOW)
    spec = importlib.util.spec_from_file_location("rustdiff_advproxy_ledger", HERE / "advproxy" / "ledger.py")
    ledger = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ledger)
    worst = ledger.run(sorted(ledger.GREEN), False)
    print("rediff against %s: %s" % (args.reference, "every GREEN file green" if worst == 0 else "NOT GREEN"))
    return worst


if __name__ == "__main__":
    sys.exit(main())
