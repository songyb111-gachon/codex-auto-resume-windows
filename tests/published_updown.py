"""The package job's download plan and scratch installers. No network access here."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "build"))

import legacy_bootstraps as legacy  # noqa: E402
import make_setup  # noqa: E402
import rust_release as release  # noqa: E402

ARCHIVES = "CAR_PUBLISHED_ARCHIVES"
EDITIONS = ("standard", "advanced")
GUARDS = {"CAR_NO_REAL_" + name: "1" for name in ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK")}
GUARDS["CODEX_AUTO_RESUME_CODEX_EXE"] = "D:/car-no-codex/codex.exe"


def plan():
    """A final cannot pin itself until after publication. Require both pins for every earlier Rust final, and take the
    tree's own version too once both are there: after its release the tree goes on under that number until the next."""
    manifest = json.loads((ROOT / "scripts/release.json").read_text(encoding="utf-8"))
    current = release.version()
    pinned = all(current in edition["sha256"] for edition in (manifest, manifest["advanced"]))

    def wanted(number):
        return (re.fullmatch(r"\d+\.\d+\.\d+", number) and legacy.order("0.6.27") <= legacy.order(number) and
                (legacy.order(number) < legacy.order(current) or (pinned and number == current)))

    versions = [tag[1:] for tag in legacy.published(ROOT, current) + ["v" + current] if wanted(tag[1:])]
    if not versions:
        raise AssertionError("no earlier Rust finals found (fetch the tags)")
    assets = []
    for edition in EDITIONS:
        template = manifest if edition == "standard" else manifest["advanced"]
        pins = template["sha256"]
        mismatch = {number for number in pins if wanted(number)} ^ set(versions)
        if mismatch:
            raise AssertionError(f"{edition} tags and release.json disagree: {sorted(mismatch)}")
        for version in versions:
            digest = pins[version]
            if not re.fullmatch("[0-9a-f]{64}", digest or ""):
                raise AssertionError(f"missing or invalid SHA-256 for {edition} {version}")
            name = release.archive_name(edition, version)
            if name != template["archive"].format(version=version):
                raise AssertionError(f"release.json names another archive for {name}")
            assets.append(dict(version=version, edition=edition, name=name, digest=digest,
                               setup=make_setup.setup_name(edition, version)))
    return assets


def verified(folder, assets):
    """Finish checking the entire set before any extraction or process start."""
    pairs = []
    for asset in assets:
        path = folder / asset["name"]
        with path.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != asset["digest"]:
                raise AssertionError(f"wrong SHA-256 for {path.name}")
        pairs.append((asset["edition"], asset["version"], path))
    return pairs


def recovery_states(version=None):
    """Read the matching tag's vocabulary, across the move of rust/ into src/. No version: this tree's."""
    suffix = "rust/crates/car-machine/src/vocab_gen.rs"
    if version is None:
        vocab = (ROOT / "src" / suffix).read_text(encoding="utf-8")
    else:
        tag = "v" + version
        path, = legacy._git(ROOT, "ls-tree", "-r", "--name-only", tag, "--", suffix, "src/" + suffix).decode().splitlines()
        vocab = legacy._git(ROOT, "show", tag + ":" + path).decode()
    domain = vocab.split("pub mod domain_states {")[1].split("\n}")[0]

    def names(field):
        return json.loads(re.search(r"pub const " + field + r": &\[&str\] = &(\[.*?\]);", domain)[1])

    return names("STATES"), names("WAITING")


# Exit without unwinding the installer's finally (which would put the original back).
# Each anchor must still occur exactly once in the installer in the built archive.
CUTS = {
    "record": "else { [IO.File]::Move($temp, $pendingPath) }",
    "tag": "Save-PendingInstall -From $origin -Running $watcherWasRunning -Version $installedVersion "
           "-Fresh:$fresh -Keep:$retainStartup -CommitChoice:(-not $provisional)",
    "journal": "if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan }",
    "moved": "$moved += @{ from = $aside; to = $pair.dst }",
    "both": "if ($pair.src -eq 'app') { Set-InstallTag }",
    "copied": "if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied }",
    "committed": "if ($canRestore) { Complete-Migration -Moved $moved }",
    "configured": "Save-PendingInstall -Version (Get-AppVersion -Root $AppDir) -From $edition -Running $needStart",
    "finished": "[IO.File]::Delete($pendingPath)",
}
CUT_EXIT = 86


class Stage:
    """The archive's own script, assets and binaries. Only the installer gets Scratch's registry and watcher."""
    def __init__(self, scratch, archive, edition, version, interrupt=False):
        import test_rust_install as proofs

        self.version = version
        self.path = scratch.folder / version
        with zipfile.ZipFile(archive) as bundle:
            marker = json.loads(bundle.read(release.MARKER))
            if (marker["version"], marker["edition"]) != (version, edition):
                raise AssertionError(f"wrong handover in {archive}: {marker}")
            bundle.extractall(self.path)
        payload = self.path / "payload"
        programs = payload / "app/bin"
        self.core = (programs / "codex-auto-resume.exe").replace(self.path / "core.exe")
        self.host = (programs / release.HOST_EXE).replace(self.path / "host.exe")
        shutil.copyfile(proofs.RELEASE["standard"] / proofs.PROOF_CORE, programs / "codex-auto-resume.exe")
        proofs.copy_python(programs, host=True)
        (payload / "CodexAutoResumeSettings.exe").write_bytes(proofs.window(b"published"))
        installer = self.path / "install/install.ps1"
        script = proofs.compose(installer.read_bytes().decode("utf-8"), scratch.lock)
        if interrupt:
            for name, anchor in CUTS.items():
                if script.count(anchor) != 1:
                    raise AssertionError(f"check the {name} interruption point in {archive}")
                script = script.replace(anchor, anchor + "\r\n" +
                                        "if ($env:CAR_CUT -ceq '%s') { [Environment]::Exit(%d) }" % (name, CUT_EXIT))
        installer.write_bytes(script.encode("utf-8"))


def way_back(scratch, stage, edition):
    """Run the installed bootstrap's actual picker over the target asset and the on-disk form."""
    import test_rust_install as proofs
    import test_rust_updown as up

    scripts = scratch.home / "app/scripts"
    source = (scripts / "bootstrap.ps1").read_text(encoding="utf-8-sig")
    tables = re.findall(r"^\$(?:PickFloor|EditionsSince|StateSchemaSince|StateReadableFrom|StateMarkSince|"
                        r"AdvancedStateSince|AdvancedReadableFrom|AdvancedMarkSince) = .*(?:\n +@\(.*)*", source, re.M)
    functions = ("Get-VersionParts", "Compare-ProductVersion", "Get-SinceValue", "Get-PinnedDigest",
                 "Get-EditionRelease", "Get-VersionVerdict", "Stop-WatcherBeforeOlder")
    script = "\n".join(["$ErrorActionPreference = 'Stop'", "Set-StrictMode -Version 2.0", *tables,
                        *(proofs.function_text(source, name) for name in functions)])
    script += r"""
$release = [IO.File]::ReadAllText($env:CAR_RELEASE) | ConvertFrom-Json
$entry = @{ Version=$env:CAR_TARGET; Prerelease=$false; Assets=@($env:CAR_ASSET) }
$StateForm = [int]$env:CAR_FORM
$row = Get-VersionVerdict $entry $env:CAR_EDITION $env:CAR_INSTALLED $env:CAR_EDITION $release $false $null $null
$row.Answer
$row.Detail
Stop-WatcherBeforeOlder -Home_ $env:CODEX_AUTO_RESUME_PLUGIN_HOME -Unpacked $env:CAR_STAGE
"""
    state = scratch.home / "config/state.sqlite"
    with state.open("rb") as stream:
        stream.seek(60)
        form = int.from_bytes(stream.read(4), "big")
    result = scratch.powershell(script, CAR_RELEASE=str(scripts / "release.json"), CAR_TARGET=stage.version,
                                CAR_ASSET=release.archive_name(edition, stage.version), CAR_EDITION=edition,
                                CAR_FORM=str(form), CAR_INSTALLED=release.version(), CAR_STAGE=str(stage.path), **GUARDS)
    answer = up.ok(result, "the installed bootstrap").splitlines()
    if answer != ["offered", "older,release,kept", "not-needed"]:
        raise AssertionError(f"the bootstrap would not keep both stores for {stage.version}: {answer}")


if __name__ == "__main__":
    if sys.argv[1:] == ["--plan"]:
        print(json.dumps(plan()))
    elif sys.argv[1:] == ["--verify"]:
        verified(Path(os.environ[ARCHIVES]), plan())
    else:
        raise SystemExit("expected --plan or --verify")
