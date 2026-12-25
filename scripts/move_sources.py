"""Temporary entry point for repository layout migration and its historical readers."""
from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests" / "migration"))
from source_layout_move import (gate_inputs, judge_layout, layout_rules, main, new_path, old_path, path_only,
                                read_digest, read_set_matches, revision_path, rewrite_text, same_reads_ast)

if __name__ == "__main__":
    raise SystemExit(main())
