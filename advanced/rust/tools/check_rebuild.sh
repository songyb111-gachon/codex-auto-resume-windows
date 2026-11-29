#!/usr/bin/env bash
# The standard binaries must not depend on whether the advanced folder exists (PLAN.md 1.1, the edition audit's check (e)).
#
#     bash advanced/rust/tools/check_rebuild.sh [--keep] [REF]      # from inside the repository; REF defaults to HEAD
#
# Builds the standard workspace's release binaries twice from REF, in two different folders of a scratch directory:
# once from an archive that holds both workspaces (the advanced one is built there too), once from an archive that
# holds only rust/. Then compares every .exe and .dll byte for byte, and counts the profile path in each (the Windows
# user name, the scratch folders, the cargo and rustup homes; tools/profile_scan.py, whose one allowance is the publisher
# handle `songyb111-gachon` and which proves its own rules on planted cases first). Exit 0 only if they are identical and
# clean.
# The advanced workspace is built a second time, from the same archive in a third folder, and its .exe and .dll
# compared to the first build's: every program is the same bytes wherever it is built (seat gate2twin, the twin of
# v0.6.26's test_two_builds_are_the_same_bytes_once_normalised for the C# hook launcher, Rust since P6 Q4). Each
# comparison requires the launcher it is the twin for: codex-auto-resume-mcp.exe in the standard one (the tag's
# test_edition_window compared the launcher with and without the advanced tree), codex-auto-resume-hook.exe in the
# advanced one. Every archive carries .codex-plugin: car-bin's build.rs reads the manifest for the MCP launcher's
# version resource.
# CAR_REBUILD_DIR names the scratch directory (default: a new temporary one). What this script made goes when it exits,
# passed, failed or stopped: the temporary folder it made, or under CAR_REBUILD_DIR only the with/, without/ and twice/ it made
# (the named folder itself and anything else in it stay). --keep leaves them for a scan. Nothing else is ever removed.
set -euo pipefail
keep=0
ref=HEAD
for argument in "$@"; do
    case $argument in
        --keep) keep=1 ;;
        -*) echo "check_rebuild.sh: unknown option $argument" >&2; exit 2 ;;
        *) ref=$argument ;;
    esac
done
repo="$(git rev-parse --show-toplevel)"
python "$repo/advanced/rust/tools/profile_scan.py" --self-test
made=""
if [ -n "${CAR_REBUILD_DIR:-}" ]; then
    work=$CAR_REBUILD_DIR
else
    work="$(mktemp -d)"
    made=$work
fi
cleanup() {
    if [ "$keep" = 1 ]; then
        echo "scratch kept (--keep): $work"
    elif [ -n "$made" ]; then
        rm -rf -- "$made"
    else
        rm -rf -- "$work/with" "$work/without" "$work/twice"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM
echo "scratch: $work ($([ "$keep" = 1 ] && echo "kept: --keep" || echo "removed when this script exits"))"
rm -rf "$work/with" "$work/without" "$work/twice"
mkdir -p "$work/with" "$work/without" "$work/twice"
git -C "$repo" archive "$ref" rust advanced .codex-plugin | tar -x -C "$work/with"
git -C "$repo" archive "$ref" rust .codex-plugin | tar -x -C "$work/without"
git -C "$repo" archive "$ref" rust advanced .codex-plugin | tar -x -C "$work/twice"
test -d "$work/with/advanced/rust" && ! test -e "$work/without/advanced" && test -d "$work/twice/advanced/rust"

build() {
    (cd "$1" && . tools/rustflags.sh release && cargo build --release --locked --jobs "${CARGO_BUILD_JOBS:-4}")
}
build "$work/with/rust"
build "$work/with/advanced/rust"
build "$work/without/rust"
build "$work/twice/advanced/rust"

status=0
# compare FIRST SECOND REQUIRED: every .exe and .dll of FIRST's release folder against SECOND's; REQUIRED must be one.
compare() {
    local names name a b
    names="$(cd "$1/target/release" && ls *.exe *.dll)"
    case " $(echo $names) " in
        *" $3 "*) ;;
        *) echo "MISSING   $3 is not among $1's binaries"; status=1 ;;
    esac
    for name in $names; do
        a="$(sha256sum "$1/target/release/$name" | cut -d' ' -f1)"
        b="$(sha256sum "$2/target/release/$name" 2>/dev/null | cut -d' ' -f1 || true)"
        if [ "$a" = "$b" ]; then echo "same      $a  $name"; else echo "DIFFERENT $name: $a vs ${b:-none}"; status=1; fi
    done
}
echo "standard, with and without the advanced tree:"
compare "$work/with/rust" "$work/without/rust" codex-auto-resume-mcp.exe
echo "advanced, built twice in two folders:"
compare "$work/with/advanced/rust" "$work/twice/advanced/rust" codex-auto-resume-hook.exe
python "$repo/advanced/rust/tools/profile_scan.py" "$work" "$(basename "${USERPROFILE:-$HOME}")" || status=1
exit $status
