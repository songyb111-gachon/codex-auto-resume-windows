"""maintainerword (the maintainer, 2026-12-08): the words that moved in files a diff holds byte for byte to the tag's.

"owner 라는 표현을 전부 프로젝트 관리자 정도로 순화하자" and "고정본도 바꿔주고": the person who runs the project is named
the maintainer, the frozen v0.6.26 copy included. Where a diff holds a file of the checkout to the tag's bytes (the panel's
CSS and JS, src/gui/Brand.cs as make_brand renders it), it compares the checkout with the tag's text after exactly these
replacements - each must be found the number of times written here, so a word that moves otherwise still fails.
Comments only: nothing here is a word the product shows.
"""
from __future__ import annotations

# {file: [(the tag's words, the checkout's words, how many times)]}
WORDING = {
    "src/codex_auto_resume/mcp/assets/panel.css": [
        ("(v0.6.11; the owner's decision of 2026-10-02)", "(v0.6.11; the maintainer's decision of 2026-10-02)", 1),
        ("the 10 of the mock he approved,", "the 10 of the mock they approved,", 1),
        ("since he asked for it smaller again on 2026-10-15", "since they asked for it smaller again on 2026-10-15", 1),
        ("/* v0.6.24 final (the owner, 2026-11-18,", "/* v0.6.24 final (the maintainer, 2026-11-18,", 1),
        ("/* v0.6.24 (owner, O11):", "/* v0.6.24 (maintainer, O11):", 1),
    ],
    "src/codex_auto_resume/mcp/assets/panel.js": [
        ("MaxDropDownItems: about ten, the owner's", "MaxDropDownItems: about ten, the maintainer's", 1),
        ("// W2 (the owner's pick, 2026-11-17)", "// W2 (the maintainer's pick, 2026-11-17)", 1),
        ("since the owner's decision of 2026-10-02", "since the maintainer's decision of 2026-10-02", 1),
        ("beside the version (the owner, 2026-10-05)", "beside the version (the maintainer, 2026-10-05)", 1),
        ("// v0.6.24 (the owner, 2026-11-19,", "// v0.6.24 (the maintainer, 2026-11-19,", 1),
    ],
    "src/gui/Brand.cs": [
        ("on the version's pill (the owner, 2026-11-18).", "on the version's pill (the maintainer, 2026-11-18).", 2),
    ],
}


def reworded(name: str, text: str) -> str:
    """The tag's `text` of file `name` with maintainerword's replacements made, each found as often as written."""
    for old, new, times in WORDING[name]:
        found = text.count(old)
        if found != times:
            raise AssertionError("maintainerword: %s holds %r %d times, not %d" % (name, old, found, times))
        text = text.replace(old, new)
    return text


PANEL = ("src/codex_auto_resume/mcp/assets/panel.css", "src/codex_auto_resume/mcp/assets/panel.js")


def approve(data):
    """The reference's answer (bytes or text) with each of the panel's tag phrases (PANEL's WORDING) replaced by the
    checkout's wherever it stands - a piece, a page, a stream, as text or as JSON escapes it (seat catjson: the panel
    diffs carry the CSS and JS inside their pages and their resources/read streams, which `reworded`'s whole-file
    comparison does not reach). Nothing else of the answer changes; a phrase that is not there is no phrase to change."""
    import json
    raw = isinstance(data, (bytes, bytearray))
    text = bytes(data).decode("utf-8", "surrogateescape") if raw else data
    for name in PANEL:
        for old, new, _times in WORDING[name]:
            for level in range(4):
                was, now = old, new
                for _ in range(level):
                    was, now = json.dumps(was)[1:-1], json.dumps(now)[1:-1]
                text = text.replace(was, now)
    return text.encode("utf-8", "surrogateescape") if raw else text
