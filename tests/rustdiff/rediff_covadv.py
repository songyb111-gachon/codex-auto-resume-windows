"""Re-diff seat covadv's family (the car-adv capability code COVERAGE-unreached.md's T5 named) and what shares its files,
against a tag.

    python -X utf8 tests/rustdiff/rediff_covadv.py --reference v0.6.26 [--only-mine] [--no-ledger]

Says which of the Python files the family follows differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`),
then runs `diffs_covadv.py` and the advanced families that diff the same modules (the saved accounts' `diffs_advaccount_*`,
the surfaces' `diffs_advsurface`) with the tag as the reference, on the bundled Python (`run.py --build --reference TAG
--reference-python bundled`), and then the advanced proxy ledger's GREEN files that reach the same car-adv code
(`advproxy/ledger.py --run`, both lanes test by test: LEDGER below). Exit 0 only when every diff is equal and every
ledger file stays GREEN. Never the real install, registry, Credential Manager, network or a real Codex: every family
keeps its own scratch homes and the CAR_NO_REAL_* guards the caller sets.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PACKAGE = "src/advanced/src/codex_auto_resume_advanced/"
FOLLOWED = [PACKAGE + name + ".py" for name in (
    "control/account", "control/autoswitch", "control/follow", "control/remote", "control/courier",
    "codex/account", "codex/restart", "engine/autoswitch", "engine/admitted", "engine/push", "engine/usage",
    "engine/updatecheck", "engine/promptqueue", "engine/subagent", "courier/telegram", "courier/__main__",
    "courier/resident", "courier/page", "courier/channels", "runtime")]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("diffs_covadv", "diffs_advaccount_pure", "diffs_advaccount_swap", "diffs_advaccount_engines",
            "diffs_advaccount_files", "diffs_advsurface")
# v0.6.26's own tests of the same code, through the advanced proxy (GREEN files; page files are the GUI lock's).
LEDGER = (
    # 1. account switching
    "test_advanced_account.py", "test_advanced_account_card_findings.py", "test_advanced_account_meters.py",
    "test_advanced_account_narrowing.py", "test_advanced_account_restart.py", "test_advanced_account_switch.py",
    "test_advanced_autoswitch.py", "test_advanced_autoswitch_ceiling_unread.py", "test_advanced_autoswitch_control.py",
    "test_advanced_autoswitch_delete_pending.py", "test_advanced_autoswitch_profiles.py",
    "test_advanced_autoswitch_quiet_wait.py", "test_advanced_autoswitch_security.py", "test_advanced_autoswitch_swap.py",
    "test_advanced_autoswitch_unknown_read.py", "test_advanced_autoswitch_verified_later.py",
    "test_advanced_failed_measurement_words.py",
    # 2. what sends or claims
    "test_advanced_prompt_follow.py", "test_advanced_push_events.py", "test_advanced_gave_up.py", "test_advanced_rules.py",
    "test_advanced_sign_in.py", "test_advanced_unknown.py", "test_advanced_keep_going.py", "test_advanced_subagent.py",
    "test_advanced_subagent_told_at_send.py", "test_advanced_prompt_queue.py", "test_advanced_prompt_images_send.py",
    "test_advanced_send_now.py",
    # 3. remote and couriers
    "test_advanced_local_api.py", "test_advanced_local_api_lan.py", "test_advanced_credentials.py",
    "test_advanced_remote_reach.py", "test_advanced_remote_structure.py", "test_advanced_resident.py",
    "test_advanced_telegram.py", "test_advanced_two_residents.py", "test_advanced_network_off.py",
    "test_advanced_courier_card.py", "test_advanced_courier_channels.py", "test_advanced_courier_process.py",
    "test_advanced_courier_start.py", "test_advanced_feed.py",
    # 4. usage and analytics
    "test_advanced_usage.py", "test_advanced_usage_switch.py", "test_advanced_idle_update_check.py",
    "test_advanced_update_check_log.py", "test_advanced_measure.py", "test_advanced_measure_v019.py",
)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--reference-python", metavar="bundled|system|PATH", default="bundled")
    parser.add_argument("--only-mine", action="store_true", help="run diffs_covadv alone")
    parser.add_argument("--no-ledger", action="store_true", help="leave the proxy ledger's files out")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag,
               "--reference-python", args.reference_python]
    for family in FAMILIES[:1] if args.only_mine else FAMILIES:
        command += ["-k", family]
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    ledger = 0
    if not (args.only_mine or args.no_ledger):
        ledger = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "advproxy" / "ledger.py"), "--run", *LEDGER,
                                 "--reference-python", args.reference_python], cwd=ROOT, stdin=subprocess.DEVNULL,
                                creationflags=NO_WINDOW).returncode
        print("proxy ledger, %d files: %s" % (len(LEDGER), "all GREEN" if ledger == 0 else "NOT ALL GREEN"))
    return 0 if diffs == 0 and ledger == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
