"""Run the repository layout tool's unit tests."""
from pathlib import Path
import runpy
import sys

if __name__ == "__main__":
    path = Path(__file__).resolve().parents[1] / "tests" / "migration"
    sys.path.insert(0, str(path))
    runpy.run_path(str(path / "test_move_sources.py"), run_name="__main__")
