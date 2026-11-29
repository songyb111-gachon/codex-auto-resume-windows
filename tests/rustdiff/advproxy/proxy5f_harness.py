"""Seat proxy5f: the matrix's slow Rust lane traced (test_advanced_matrix_stop_reset ran past 50 minutes on Rust, 17 on
the reference) - not car-adv's.

Timed per call (scratchpad car-v0627-proxy5f-prof.py: each advserve read charged to the request it answers): of
NoStop.test_five_first's 129 s on Rust, 61 s were 60 `arming.arm` calls, ~1 s each, where the reference's arm takes
~0.14 s. Inside car-adv's arm (a timing build): `catalogs.complete_in` ~2 s, everything else under 3 ms - and
complete_in only reads the 22 catalogs (5 MB): read from the package's folder, car-words' reader takes 0.25 s for all
22. The difference is the folder: runtime.py's `_Catalogs` gave each runtime a fresh COPY of the catalogs in %TEMP%,
and the first open of a newly written file is scanned by the PC's antivirus - the reference's own reader takes 2.1 s on
such a fresh copy too, then 0.26 s and 0.14 s (the same files). The reference lane reads the package's files, scanned
once; the Rust lane met fresh copies with every runtime a test made (the matrix makes one per case and per restart).

So the copy is a hard link where the volume allows it (the same file, already scanned: nothing new to scan), and a
copy only where it does not. A link also reads what the handed-in file says now, as the reference's Catalogs reads its
own directory - car-adv keeps what it read, as the reference keeps its cache.
"""
from __future__ import annotations

import os
import shutil


def place(source, target) -> None:
    """`target` made the file `source`: a hard link, else a copy."""
    try:
        os.link(source, target)
    except OSError:
        shutil.copyfile(source, target)
