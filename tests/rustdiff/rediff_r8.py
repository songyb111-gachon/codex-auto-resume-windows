"""Run the R8 claim, arming, runtime and engine comparisons with the usual reference and verdicts."""
from __future__ import annotations

import sys

import rediff_adv72a
import rediff_r3
import rediff_r4


FAMILIES = tuple(dict.fromkeys((*rediff_r3.FAMILIES, *rediff_r4.FAMILIES, *rediff_adv72a.FAMILIES)))


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    if "-k" not in args:
        for family in FAMILIES:
            args.extend(("-k", family))
    return rediff_r3.main(args)


if __name__ == "__main__":
    sys.exit(main())
