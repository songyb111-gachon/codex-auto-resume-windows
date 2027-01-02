"""The part of main's tests whose inputs include the release tags. Run after taking the Rust build."""
import os
import sys

import rust_lanes as lanes

# Include readers of fixed older tags and their shared helpers, as well as the readers of the whole list.
# The setup and GUI documentation checks also depend on the release tree.
CORE = """
app_server_check app_server_unmatched_older brand bughunt_install compat compat_readers continuation
control_v3 convergence conversation_message defaults_golden downgrade gui_own_values
installer_blocked_program installer_left_launcher installer_ownership installer_today legacy_bootstraps
native_install place_mark privacy_claims private_release published_programs ref26 released_calls released_calls_1 released_calls_2
released_calls_3 released_calls_4 rev_install review9_install rust_baseline_tools
rust_edition_left rust_install rust_install_undo_state rust_instfix rust_oldproof rust_oldup
rust_release rust_settings_additions rust_updown rustdiff_refguard schema_golden schema_v4 schema_v5 settings setup
setup_again setup_answers setup_words state_readable_from store tag_amendments
version_picker version_rule window_core
""".split()
PROXY = ("schema_v8", "state_options", "usagestop_legacy_hold")
FILES = (["tests/test_%s.py" % name for name in CORE] +
         ["src/advanced/tests/test_advanced_%s.py" % name for name in PROXY])


def parts(lane, count):
    paths = [path for path in FILES if path.startswith("src/" if lane == "proxy" else "tests/")]
    missing = set(paths) - set(lanes.deal.lane_files(lane))
    if missing:
        raise SystemExit("tag readers missing from %s: %s" % (lane, sorted(missing)))
    return lanes.parts_module().deal(paths, count, lanes.deal.durations(lane))


def main(kind, part):
    lane = "proxy" if kind == "proxy" else os.environ["CODEX_AR_EDITION"]
    index, count = lanes.parts_module().parse_part(part)
    paths = parts(lane, count)[index - 1]
    if not paths:
        raise SystemExit("empty tag part " + part)
    if lane == "proxy":
        os.environ.update({k: v for k, v in lanes.ENVIRONMENT.items() if k != "CODEX_AR_CORE"})
        ledger = lanes.deal.ledger()
        ledger.refpython.select("bundled")
        names = lanes.deal.run_names(paths)
        if any(ledger.page_file(name) for name in names):
            raise SystemExit("a tag reader needs the window lane")
        return ledger.run(names, False)
    if "tests/test_rust_release.py" in paths:
        # EntryRunTests skips without either binary.
        for name in ("python.exe", "car-core-proof.exe"):
            if not (lanes.ROOT / "src/rust/target/release" / name).is_file():
                raise SystemExit("missing release proof binary: " + name)
    return lanes.run_files(lane, paths, None, True, [])


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
