"""Seat covadv: car-adv capability code no other test or diff reached (COVERAGE-unreached.md, T5), each group's answers
the reference tag's on its own and car-adv's through the advanced proxy, line by line (covadv.py says how)."""
from __future__ import annotations

import subprocess
import unittest

from rustdiff import covadv, reference

# The Python both lanes run must be the tag's: the proxy lane forwards only what advproxy/table.py names and runs the rest
# of the tag's tree as it is, so a checkout whose src/ or advanced/src differed from the tag would compare something else.
SOURCES = ("src", "advanced/src")


class SameSource(unittest.TestCase):
    def test_the_checkout_runs_the_tags_python(self):
        done = subprocess.run(["git", "-C", str(covadv.ROOT), "diff", "--stat", reference.TAG, "--", *SOURCES],
                              capture_output=True, text=True, creationflags=covadv.advref.NO_WINDOW)
        if done.returncode != 0:
            self.skipTest("%s is not in this checkout" % reference.TAG)
        self.assertEqual(done.stdout.strip(), "", "src/ or advanced/src differs from %s" % reference.TAG)


class CovAdvDiff(unittest.TestCase):
    def compare(self, group, at_least):
        python, python_error, python_rc = covadv.run(group, False)
        rust, rust_error, rust_rc = covadv.run(group, True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertGreater(len(python), at_least, "the scenarios ran to their end")
        for number, (want, got) in enumerate(zip(python, rust), 1):
            self.assertEqual(want, got, "%s line %d" % (group, number))
        self.assertEqual(len(python), len(rust))

    def test_the_account_card_and_the_restart_s_busy_rule(self):
        """control/account.rs (view, switch, restart and every helper), engine/autoswitch.rs live_busy_with."""
        self.compare("account", 300)

    def test_the_remote_cards(self):
        """control/remote.rs api_view, api_token_new, pair_state and every helper they read (port, the state words,
        the recorded addresses, the saved token and chat)."""
        self.compare("remote", 100)

    def test_the_courier_card(self):
        """control/courier.rs view, save and the pairing: every channel's address and secret checked, what is kept,
        the refusals, a Credential Manager that refuses, the pairing's start and its time."""
        self.compare("courier", 80)

    def test_the_wrap_up_s_previews(self):
        """engine/usage.rs previews through the arming's wordings view: no reading, live and stale windows, other
        buckets, every option and Custom wording, the continuation language, damaged settings."""
        self.compare("usage", 40)

    def test_the_push_notices_hook(self):
        """engine/push.rs notice through the advanced plug: watched and armed, every event and its category, the task's
        number, the time a notice carries (numbers, a boolean, words, none), paused or not told, no events picked."""
        self.compare("push", 30)


if __name__ == "__main__":
    unittest.main()
