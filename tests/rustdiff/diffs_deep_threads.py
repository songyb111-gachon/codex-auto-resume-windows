"""portfixb b3, AUDIT-v0628 :195: a document nested as deep as the bundled Python 3.14.10 reads, on a thread the product made.

car-machine's JSON reader takes what 3.14.10's `json.loads` takes (nearly 17,000 levels) and reads it with a list of its
own; dropping the value it gives back recurses, and a value that deep aborts a thread of std's ordinary 2 MB - the whole
process with it. The Stop hook is the plainest case: Codex hands it one document on standard input, and its handler reads
it on a worker thread of its own (`stop-hook`), as the tag's does. The tag reads a deep array or object, finds no stop in it
and passes (code 0, nothing written); here the same input goes through car-adv's `handler::main`. Every other product thread
that can hold a document is held to `car_machine::stack` by tests/test_rust_deep_threads.py.
"""
from __future__ import annotations

from rustdiff import advreport
from rustdiff.diffs_advhook_handler import MAIN_SCRIPT

RECORD: list[str] = []

DEEP_SCRIPT = MAIN_SCRIPT.split("good = json.dumps(stop())")[0] + r'''
for depth in (2000, 6000, 12000, 16000, 16500):
    main_case(["--home", "x"], "[" * depth + "]" * depth)
    main_case(["--home", "x"], '{"a": ' * depth + "1" + "}" * depth)
    # the stop itself, with one key that holds the deep part: read through the allow-list, the rest dropped
    main_case(["--home", "x"], json.dumps(stop())[:-1] + ', "extra": ' + "[" * depth + "]" * depth + "}")
finish()
'''


class DeepDocumentOnTheHookThread(advreport.ReportDiff):
    EXAMPLE = "advhook"

    def test_a_deep_document_on_the_stop_hook_s_thread(self):
        found = self.family(DEEP_SCRIPT, label="hook-deep", expect_cases=15)
        codes = sorted({result["ok"]["code"] for result in found["results"]})
        self.assertEqual(codes, [0])
        RECORD.append("deep documents on the stop hook's thread: %d inputs to 16,500 levels answer as the tag's (code 0)"
                      % len(found["cases"]))
