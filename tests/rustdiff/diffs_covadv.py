"""Seat covadv: car-adv capability code no other test or diff reached (COVERAGE-unreached.md, T5), each group's answers
the reference tag's on its own and car-adv's through the advanced proxy, line by line (covadv.py says how)."""
from __future__ import annotations

import subprocess
import unittest

from rustdiff import covadv, intended, reference

# The Python both lanes run must be the tag's: advref.run puts the tag's own trees (advref.trees, taken out of git) on the
# path of both lanes, and the proxy lane forwards only what advproxy/table.py names and runs the rest of that tree as it is.
# The checkout's own src/ and src/advanced/src are not run (on the beta line they differ from the tag by design), so the check
# is that the trees run are the tag's files, every one, and none of them the checkout's. The core catalogs give the values
# v0.6.29's review changed (seat l10n): every one of them is held to the standard reference's copy, which diffs_intended holds
# to the tag's own catalog key by key (test_the_reference_speaks_the_reviewed_values_and_nothing_else_of_ours).
SOURCES = ("src/codex_auto_resume", "advanced/src/codex_auto_resume_advanced")
CRLF, LF = bytes((13, 10)), bytes((10,))


class SameSource(unittest.TestCase):
    def test_both_lanes_run_the_tags_python(self):
        listed = subprocess.run(["git", "-C", str(covadv.ROOT), "ls-tree", "-r", "--name-only", reference.TAG, "--", *(covadv.advref.revision_path(covadv.ROOT, reference.TAG, name) for name in SOURCES)],
                                capture_output=True, text=True, encoding="utf-8", errors="replace",
                                creationflags=covadv.advref.NO_WINDOW)
        if listed.returncode != 0:
            self.skipTest("%s is not in this checkout" % reference.TAG)
        core, advanced = covadv.advref.trees(reference.TAG)
        root = core.parent
        self.assertEqual(advanced, root / covadv.advref.revision_path(covadv.ROOT, reference.TAG, "advanced/src"), "both trees come from one extraction of %s" % reference.TAG)
        checkout = covadv.ROOT.resolve()
        self.assertFalse(root.resolve() == checkout or checkout in root.resolve().parents,
                         "the lanes run the checkout's src, not %s's" % reference.TAG)
        wanted = set(listed.stdout.split())
        found = {path.relative_to(root).as_posix() for folder in (core, advanced) for path in folder.rglob("*")
                 if path.is_file()}
        self.assertEqual(found, wanted, "the trees run are %s's files, every one" % reference.TAG)
        spoken = {name for name in wanted if name.startswith("src/codex_auto_resume/locales/") and name.endswith(".json")}
        self.assertEqual(len(spoken), 22)
        for name in sorted(spoken):
            self.assertEqual((root / name).read_bytes().replace(CRLF, LF),
                             (reference.package().parent / name).read_bytes().replace(CRLF, LF),
                             "%s is the reference's: the tag's with the reviewed values" % name)
        for name in sorted(wanted - spoken)[::25]:
            blob = subprocess.run(["git", "-C", str(covadv.ROOT), "show", "%s:%s" % (reference.TAG, name)], capture_output=True,
                                  creationflags=covadv.advref.NO_WINDOW).stdout
            # git archive writes the checkout's line endings (.gitattributes); the text is what is compared
            self.assertEqual((root / name).read_bytes().replace(CRLF, LF), blob.replace(CRLF, LF), "%s is the tag's" % name)


class CovAdvDiff(unittest.TestCase):
    def compare(self, group, at_least):
        python, python_error, python_rc = covadv.run(group, False)
        rust, rust_error, rust_rc = covadv.run(group, True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertGreater(len(python), at_least, "the scenarios ran to their end")
        for number, (want, got) in enumerate(zip(python, rust), 1):
            # v0.6.29 (seat fixsurf): through the intended differences' rails, each line named by its group and label.
            intended.held_where_named(self, group, [number, want.split(" ")[0]], want, got, want == got,
                                      "%s line %d" % (group, number))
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
