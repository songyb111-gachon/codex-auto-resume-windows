"""The Rust archive's installer says which engines its `engine-trusted` check lets it launch: since the no-upkeep plan's
NU8 (v0.6.27 beta.2; DECISIONS.md "The no-upkeep plan's questions"), the core answers 0 for an engine signed exactly as
OpenAI ('openai_signature') or exactly as the Store-installed Codex app package's main ('package_signer'), through the
watcher's own function. The comment above the call is the only place in build/rust_install/install.ps1 that says so, and
must not tell a reader v0.6.26's one-signer rule. Text only: nothing runs.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
INSTALLER = ROOT / "build" / "rust_install" / "install.ps1"


def comment() -> str:
    text = INSTALLER.read_text(encoding="utf-8-sig")
    call = text.index("& $RuntimeCore 'engine-trusted' $engine")
    start = text.rindex("WinVerifyTrust", 0, call)
    return re.sub(r"\s*#\s*", " ", text[start:call])


class EngineTrustCommentTests(unittest.TestCase):
    def test_the_comment_names_both_signatures_the_core_trusts(self):
        said = comment()
        self.assertIn("'openai_signature'", said)
        self.assertIn("'package_signer'", said, "NU8: the Codex app package's signer is trusted too")
        self.assertRegex(said, r"Store-installed Codex app package", "which package's signer")

    def test_the_comment_no_longer_says_openai_signature_alone(self):
        self.assertNotIn("answers 0 only where codex/pairing.official_engine says (True, 'openai_signature')", comment())


if __name__ == "__main__":
    unittest.main()
