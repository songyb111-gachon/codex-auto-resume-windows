"""The installed core, its native window and the wire the window consumes.

car-window/src/bridge/process.rs exercises both command lines and the child tree.
The window consumes car-words catalogs built into the binary. There is no disk key.
"""
from pathlib import Path
import re
import subprocess
import unittest

import current_words

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "src/rust/crates"
NO_WINDOW = 0x08000000


class SourceTests(unittest.TestCase):
    def test_the_one_shot_bridge_runs_the_core_s_bridge_with_the_argument_on_stdin(self):
        process = (CRATES / "car-window/src/bridge/process.rs").read_text(encoding="utf-8")
        self.assertIn("program.with_streams(Stream::Piped, Stream::Piped, Stream::Null)", process)
        self.assertIn("input.write_all(argument.as_bytes())", process)
        self.assertNotIn("python", process.split("#[test]", 1)[0].lower())

    def test_repair_runs_the_core_s_setup_under_the_install_lock(self):
        worker = (CRATES / "car-window/src/maintenance/worker.rs").read_text(encoding="utf-8")
        self.assertIn("car_platform::names::INSTALL_LOCK", worker)

    def test_catalog_changes_rebuild_the_embedded_words(self):
        build = (CRATES / "car-words/build.rs").read_text(encoding="utf-8")
        self.assertIn('println!("cargo:rerun-if-changed=locales/{name}")', build)
        self.assertIn('output.join("catalogs.rs"), generated', build)
        source = (CRATES / "car-words/src/l10n.rs").read_text(encoding="utf-8")
        self.assertIn('include!(concat!(env!("OUT_DIR"), "/catalogs.rs"))', source)

    def test_only_the_edition_sentinel_and_fixtures_name_python_sources(self):
        found = {}
        for crate in ("car-window", "car-installer"):
            for path in (CRATES / crate / "src").rglob("*.rs"):
                for line in path.read_text(encoding="utf-8").splitlines():
                    if not line.lstrip().startswith("//"):
                        for literal in re.findall(r'"([^"]*\.pyw?\b[^"]*)"', line):
                            found.setdefault(path.relative_to(CRATES).as_posix(), []).append(literal)
        # Edition sentinels and their negative case.
        self.assertEqual(found, {
            "car-window/src/app/pill_tests.rs": ["__init__.py"],
            "car-installer/src/archive.rs": ["payload/app/src/{ADVANCED_PACKAGE}/__init__.py",
                                             "__init__.py", "other.py", "__init__.py"],
            "car-installer/src/look.rs": ["__init__.py"] * 3,
            "car-installer/src/contracts/choices.rs": ["__init__.py"],
        })

    def test_the_build_scripts_keep_the_obsolete_launchers_out(self):
        for gone in ("RuntimeChoice.cs", "McpLauncher.cs", "HookLauncher.cs"):
            for script in ("rust_release.py", "gui_stamp.py"):
                self.assertNotIn(gone, (ROOT / "scripts/build" / script).read_text(encoding="utf-8"))

    def test_setup_uses_only_the_native_carrier_and_its_manifest(self):
        builder = (ROOT / "scripts/build/make_setup.py").read_text(encoding="utf-8")
        self.assertIn('workspace, "-p", "car-installer", "--bin", "car-setup-carrier"', builder)
        self.assertIn('NATIVE_MANIFEST = "src/rust/crates/car-installer/setup.manifest"', builder)
        for obsolete in ("src/gui/", "src/setup/window/", "csc.exe", "System.Windows.Forms.dll"):
            with self.subTest(obsolete=obsolete):
                self.assertFalse(obsolete in builder, obsolete)

    def test_close_and_setup_name_the_unsaved_page_alike(self):
        from codex_auto_resume import l10n
        for locale in l10n.available():
            with self.subTest(locale):
                words = current_words.read(locale)
                setup = words["installer.done.unsaved"]
                if locale == "en":
                    self.assertIn("on the {page} page", setup)
                if locale == "ko":
                    self.assertIn("'{page}' 페이지에", setup)
                question = words["dashboard.close.unsaved"]
                self.assertEqual(question.count("{page}"), 1)
                prefix = re.split(r"[.。]| บันทึก", setup, maxsplit=1)[0]
                self.assertTrue(question.startswith(prefix))
                self.assertNotEqual(words["dashboard.close.keep"], words["dashboard.close.discard"])

    def test_the_wire_the_window_reads_is_untouched(self):
        """The replies are the bridge's, byte for byte; the consumer-fields test is the reference's and unchanged."""
        # From 0622dbeb3: the consumer-field scan leaves the host's surfaces out, which read the core's events
        # (car-host's tables, test_host_contract), not a bridge answer; nothing of the wire changed with it. From 2017a395d
        # the host shell's two receivers (car_start's reply, a pump event) placed in LOCAL, for the same
        # reason; tests/golden/bridge is still 0622dbeb3's. From 5b583edb0 (beta.2): one KNOWN_DRIFT field, the
        # unknown-label sentence the status reply carries only while the self-check names one. From 33434e951:
        # strings.json carries the power card's no_power_action line, an intended difference
        # (tests/tag_amendments.json, decision audit-O); every other bridge golden is still 0622dbeb3's. From 109b2b939
        # (beta.3): 8c5539850 names the Worked here and Send route reads (`local`,
        # `checks.protocol_queue_add_method`) in KNOWN_DRIFT, carried by the Rust core's view and not by the tag's goldens,
        # which stay as they were; and maintword's d0da80e95 rewords its comments. The file as the beta.3 merge left it.
        # From 44fa089e3 (beta.3): strings.json carries the eight Worked here and Send route words and the longer
        # Compatible meaning (6de56802b, decision beta-features) and the three words moved into every catalog
        # (decision catjson) - added words of the strings reply, which the window looks up by key; every other bridge
        # golden is still 0622dbeb3's. From 43eccb34d (beta.5, decision codex-wait): strings.json carries the three
        # installer words of the uninstall's wait for Codex (tests/tag_amendments.json) - added words of the strings
        # reply, every other bridge golden still 0622dbeb3's. From e02231221 (beta.6, decision setupfive): strings.json
        # carries installer.options.advanced_help_kept, the Options page's line for kept advanced choices - an added word,
        # every other bridge golden still 0622dbeb3's. From 0a3764e74 (beta.8, Discussion #76, decision beta-features):
        # strings.json carries History's six filter words and View logs - added words of the
        # strings reply, every other bridge golden still 0622dbeb3's. From d8b732a1a (the v0.6.27 final, decision histrange):
        # strings.json carries the date filter's words of the person's own period, and from 343b7cc25 the
        # fourteen of its Custom period dialog; and from 1ed106322
        # diag.memory_now, Diagnostics' Current memory row - added words of the
        # strings reply, every other bridge golden still 0622dbeb3's. From 5484fb714 (the same row) the consumer-fields test
        # names the dashboard reply's watcher.memory_now in KNOWN_DRIFT: carried by the Rust core alone, no golden changed.
        # From 0bf1d54ed (issue #80): strings.json carries installer.done.blocked, the Finish page's sentence where a security
        # program may have taken one of our programs - an added word, every other bridge golden still 0622dbeb3's.
        # From 6fdd5812e (v0.6.29, decision words0629): twenty-four sentences of strings.json are the catalog's
        # reviewed ones, no key added, taken away or moved - words the window looks up by key; every other bridge golden is
        # still 0622dbeb3's.
        # From 838bbae96 (v0.6.30, standards J10): the notes of reset-budget.json and retry-now.json say that every safety
        # check still applies - no key added, taken away or moved, every other bridge golden still 6fdd5812e's.
        # From b11752c54 (v0.6.30, Discussion #84): strings.json carries the three words a sorted heading says to a screen
        # reader - added words of the strings reply, every other bridge golden still 838bbae96's.
        # From 65c2b0e5f (v0.6.30): strings.json carries the sentence for an install held back by unsaved settings - an added
        # word - and the uninstall's sentence says "may still be"; every other bridge golden still b11752c54's.
        # 609cd9c39 moved the consumer check to Rust and split out the field list. From 202852a71 (v0.6.30) that list names
        # two fields of the shared wait (all_wait in Diagnostics and in the heading), carried by the Rust core alone.
        # From f5a263e41 (v0.6.31) it names two counts an order's answer carries only where there is something to say, a sent
        # message still being taken back and a usage limit not written down, and where a test's own reply is made.
        for consumer, seen in (("tests/test_consumer_fields.py", "609cd9c39"), ("tests/native_fields.py", "f5a263e41")):
            base = subprocess.run(["git", "show", seen + ":" + consumer], cwd=ROOT, capture_output=True,
                                  timeout=60, creationflags=NO_WINDOW)
            if base.returncode:
                self.skipTest("git could not compare with the seat's base: " + base.stderr.decode(errors="replace")[-200:])
            self.assertEqual((ROOT / consumer).read_bytes().replace(b"\r\n", b"\n"), base.stdout, consumer)

        # The tab with unsaved changes supplies its own title. Pin every other byte of the reply.
        strings = "tests/golden/bridge/strings.json"
        prior = subprocess.run(["git", "show", "65c2b0e5f:" + strings], cwd=ROOT, capture_output=True,
                               timeout=60, creationflags=NO_WINDOW, check=True).stdout
        old = b'"installer.done.unsaved": "You have unsaved changes in Settings.'
        self.assertEqual(prior.count(old), 1)
        expected = prior.replace(old, old.replace(b"in Settings.", b"on the {page} page."), 1)
        anchor = b'          "installer.done.open": "Open the Dashboard",'
        for line in (
            b'"dashboard.close.unsaved": "You have unsaved changes on the {page} page. Close without saving?",',
            b'"dashboard.close.keep": "Keep editing",',
            b'"dashboard.close.discard": "Close without saving",',
        ):
            self.assertEqual(expected.count(anchor), 1)
            expected = expected.replace(anchor, b"          " + line + b"\n" + anchor, 1)
        # From PR #87 (v0.6.30): the name and the help of the setting for conversations made by agents.
        for before, line in (
            (b'"field.recover_auth_service_transient"',
             b'"field.allow_agent_created_threads": "Recover agent-created conversations",'),
            (b'"help.project_policy"',
             b'"help.allow_agent_created_threads": "This also recovers turns started by the Codex queue or a goal '
             b'and uses your allowance.",'),
        ):
            self.assertEqual(expected.count(b"          " + before), 1)
            expected = expected.replace(b"          " + before, b"          " + line + b"\n          " + before, 1)
        # From c717f7282 (v0.6.31): what a changed message asks before it is closed, and when a last check is tried again.
        # And from dc09986f6: the installer that finishes an installation begun with other options.
        for before, line in (
            (b'"confirm.clear"', b'"confirm.close_message": "Close without saving your changes to the message?",'),
            (b'"pending.unavailable"',
             b'"pending.retry_message": "Could not finish the last check before sending. Next try at {time}.",'),
            (b'"installer.maintain.heading"',
             b'"installer.done.continue_with": "Continue with the original account and options using the v{version} '
             b'{edition} installer.",'),
        ):
            self.assertEqual(expected.count(b"          " + before), 1)
            expected = expected.replace(b"          " + before, b"          " + line + b"\n          " + before, 1)
        # The documented read and its three names follow the send route.
        route = next(row for row in expected.splitlines(keepends=True) if b'"compat.route.meaning":' in row)
        self.assertEqual(expected.count(route), 1)
        added = (
            b'          "compat.read.documented": "Codex\'s database changed. For recoveries already waiting, the app can ask Codex itself for this: {what}",\n'
            b'          "compat.read.history": "history",\n'
            b'          "compat.read.queue": "queue",\n'
        )
        expected = expected.replace(route, route + added)
        # e9d397c75 added the history budget and log order, and changed the installer advice.
        for before, line in (
            (b'"why.home_lock_unavailable"', '"why.history_page_budget": "This conversation’s history is too long to read in one pass.",'.encode("utf-8")),
            (b'"logs.none"', b'"logs.newest_first": "{shown} of {matched} matching lines, newest first",'),
        ):
            anchor = b"          " + before
            self.assertEqual(expected.count(anchor), 1)
            expected = expected.replace(anchor, b"          " + line + b"\n" + anchor, 1)
        old = (b'"installer.done.plugin_left": "Codex did not answer within {minutes} minutes, so its plugin '
               b'may still be registered there and point at the removed folder. When Codex answers again, '
               b'remove the plugin in Codex, or run the two commands in the log below.",')
        new = (b'"installer.done.plugin_left": "Codex did not answer within {minutes} minutes. When it '
               b'responds, check the plugin path. Only if it points to the removed folder should you remove '
               b'the plugin in Codex or run the two commands in the log below.",')
        self.assertEqual(expected.count(old), 1)
        expected = expected.replace(old, new, 1)
        self.assertEqual((ROOT / strings).read_bytes().replace(b"\r\n", b"\n"), expected)

        done = subprocess.run(["git", "diff", "--quiet", "65c2b0e5f", "--", "tests/golden/bridge",
                               ":(exclude)" + strings], cwd=ROOT,
                              capture_output=True, timeout=60, creationflags=NO_WINDOW)
        if done.returncode not in (0, 1):
            self.skipTest("git could not compare with the seat's base: " + done.stderr.decode(errors="replace")[-200:])
        self.assertEqual(done.returncode, 0, "tests/golden/bridge changed since 65c2b0e5f")


if __name__ == "__main__":
    unittest.main()
