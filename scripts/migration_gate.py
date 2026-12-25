"""Compatibility import for the repository's layout proof."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests" / "migration"))
from frozen_gate import gate_source, judge_baseline
