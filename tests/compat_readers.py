"""Which code answers for a release that is asked whether it takes the compatibility data on main.

Up to v0.6.30 a release's tag holds the Python that read the data, and that is asked. From v0.6.31 on the product's Rust is the only
reader there is, and a tag holds no Python. Its reader is the one v0.6.26 had all the same: no version goes out before its own release
run has compared the two (release.yml's `rustdiff` job, `publish` waits for it). So v0.6.26's reader answers for such a release, with
that release's own version and bundled data - but only where the tag itself carries that comparison and names no difference in it.

Not a test module: tests/test_compat.py asks with it and tests/test_compat_readers.py holds it.
"""
from __future__ import annotations

import json

PUBLISHED = "v0.6.26"
PACKAGE = "src/codex_auto_resume/compat/__init__.py"
FAMILY = "diffs_leaves_domain"
COMPARED = ("compat.parse_document", "compat.decode", "compat.parse_version", "compat.product_key")


def reader(tag, shown):
    """The tag whose Python answers for `tag`; `shown(path)` is that tag's file, or None."""
    if shown(PACKAGE) is not None:
        return tag
    family, named = shown("tests/rustdiff/%s.py" % FAMILY), shown("tests/rustdiff/intended.json")
    missing = [name for name in COMPARED if '"%s"' % name not in (family or "")]
    if missing or named is None:
        raise AssertionError("%s has no Python reader of the data and no comparison of its Rust one with %s's: %s"
                             % (tag, PUBLISHED, ", ".join(missing) or "no list of the differences that are meant"))
    meant = [entry["id"] for entry in json.loads(named) if entry["family"] == FAMILY]
    if meant:
        raise AssertionError("%s's reader of the data differs from %s's where %s say so: ask that release's own"
                             % (tag, PUBLISHED, ", ".join(meant)))
    return PUBLISHED
