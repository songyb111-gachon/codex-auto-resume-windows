"""Daily Windows probe, offline judge and issue writer, each a job of its own.

Only look runs a package. Its output is untrusted, even when the version was chosen by hand.
python -I scripts/codex_early.py judge < report.json previews the first issue with an empty history.
"""
import base64
import ctypes
from datetime import datetime, timezone
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time
import traceback
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/build"))
import ref26
with ref26.tool_imports(advanced=True):
    from codex_auto_resume import config
    from codex_auto_resume.codex.appserver import PROTOCOL_METHODS
    from codex_auto_resume.codex.transport import Backend, REQUIRED_QUEUE_FLAGS
    from codex_auto_resume.codex.paths import DB_KINDS, newest_generation
    from codex_auto_resume.compat.model import parse_version
    from codex_auto_resume_advanced import autocheck as auto

MIB = 1024 * 1024
LIMIT = 65536
PIN = json.loads((ROOT / "tests/data/codex_early.json").read_text("utf-8"))
REPO = "songyb111-gachon/codex-auto-resume-windows"
REGISTRY = "https://registry.npmjs.org/"
PACKAGE = "@openai/codex"
NATIVE = PACKAGE + "-win32-x64"
TABLES = {role: {t: set(cols) for t, cols in tables.items()} for role, (_, tables) in DB_KINDS.items()}
# car-codex/src/paths.rs makes the byte hint optional. source/turns.rs also reads these.
TABLES["history"]["thread_turns"].discard("rollout_end_byte_offset")
TABLES["history"]["thread_items"].add("rollout_ordinal")
TABLES["history"]["thread_history_projection_state"] = {"thread_id", "next_rollout_byte_offset"}


def requirements():
    """One key per requirement, even where more than one check reads it."""
    for method in auto.SANE_METHODS.union(PROTOCOL_METHODS):
        yield method, auto.Row(methods=(method,))
    for field in ("threadId", "queuedSubmissionId"):
        yield "thread/queue/delete." + field, auto.Row(params=(("thread/queue/delete", field),))
    for row in auto.CHECKS.values():
        for group in ("methods", "requests", "params", "fields", "words"):
            for item in getattr(row, group):
                name = item if isinstance(item, str) else ".".join(item)
                yield name, auto.Row(**{group: (item,)})
        if row.feature:
            yield row.feature, auto.Row(feature=row.feature)


ROWS = dict(requirements())
BASE = dict(PIN["required"])
BASE.update(dict.fromkeys(ROWS, "ok"))
for tables in TABLES.values():
    for table, columns in tables.items():
        BASE[table] = "ok"
        BASE.update({table + "." + column: "ok" for column in columns})
# No generation or journal preference. Neither an unmade database nor an unmade lock proves loss.
OBSERVED = {"locks", "help.remote"} | {role + suffix for role in TABLES for suffix in (".number", ".journal")}
KEYS = set(BASE) | OBSERVED


def require(condition):
    if not condition:
        raise ValueError("unexpected data")


def exact(value):
    return (isinstance(value, str) and len(value) <= 48 and value.isascii() and
            not re.search(r"(^|\.)0[0-9]|\s", value)
            and parse_version("codex-cli " + value) is not None)


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def validate(raw):
    require(len(raw) <= LIMIT)
    rows = json.loads(raw, object_pairs_hook=unique)
    require(type(rows) is list and 1 <= len(rows) <= 2)
    for row in rows:
        require(type(row) is dict and row.keys() == {"version", "runs"} and exact(row["version"]))
        require(type(row["runs"]) is list and len(row["runs"]) == 2)
        for facts in row["runs"]:
            require(type(facts) is dict and facts.keys() == KEYS)
            for name, value in facts.items():
                if value is None:
                    continue
                if name.endswith(".number") or name == "help.exit":
                    require(type(value) is int and 0 <= value <= (255 if name == "help.exit" else 999999999))
                elif name.endswith(".journal"):
                    require(value in ("wal", "delete", "persist", "truncate", "off", "memory"))
                elif name == "help.stream":
                    require(value in ("stdout", "stderr", "gone"))
                elif name == "locks":
                    require(value == "ok")
                elif name in ("schema", "handshake", "version"):
                    require(value in ("ok", "gone", "changed"))
                else:
                    require(value in ("ok", "gone"))
    return rows


def judge(facts):
    def verdict(name, value):
        if value is None:
            return "not looked at"
        if value == "gone":
            return "gone"
        if value == "changed" or value != BASE.get(name, value):
            return "changed"
        return "same"
    return {k: verdict(k, v) for k, v in facts.items()}


def sentence(name):
    if name == "version":
        return "The version check no longer gives the expected version line. The app may miss a compatibility warning."
    if name.startswith("help."):
        what = {"exit": "The queue help command failed", "stream": "Queue help left the normal output",
                "message": "Queue help lost the message option", "thread": "Queue help lost the conversation option"}
        return what[name[5:]] + ". The app may be unable to queue a recovery."
    if name == "handshake":
        return "The local server did not complete its startup check. Recoveries may wait for a usage check."
    if name == "schema":
        return "Codex no longer produced a usable list of calls. The app may be unable to check recovery support."
    if name in ROWS:
        return "The local server no longer lists a required call or field. Some recoveries may stop."
    return "A required part of the local history or queue is missing. The app may miss an interruption or its recovery."


def plan(rows, history, today):
    seen = set()
    for issue in history:
        if "pull_request" in issue or issue["user"]["login"] != "github-actions[bot]":
            continue
        marks = re.findall(r"<!-- codex-early ([0-9a-f]{64}) -->", issue["body"] or "")
        if marks and issue["created_at"][:10] == today:
            return None
        seen.update(marks)
    for row in rows:
        first, second = row["runs"]
        if first != second:
            continue
        lines, marks = [], []
        for name, result in sorted(judge(first).items()):
            if name not in BASE or result not in ("changed", "gone"):
                continue
            key = json.dumps([name, BASE[name], first[name]]).encode()
            mark = hashlib.sha256(key).hexdigest()
            if mark not in seen:
                marks.append("<!-- codex-early " + mark + " -->")
                line = "- " + sentence(name)
                if line not in lines:
                    lines.append(line)
        if marks:
            version = row["version"]
            intro = f"Codex {version} differed from the checks for Codex {PIN['version']} twice."
            note = ("This automatic test ran on a clean Windows machine without signing in. "
                    "It sent no message and does not prove that a recovery works.")
            return {"title": f"Codex {version} may affect automatic recovery",
                    "body": "\n\n".join([intro, "\n".join(lines), note, "\n".join(marks)])}


def read_limit(stream, size):
    data = stream.read(size + 1)
    require(len(data) <= size)
    return data


def github(path, issue=None):
    headers = {"Authorization": "Bearer " + os.environ["GH_TOKEN"], "Content-Type": "application/json"}
    payload = json.dumps(issue).encode() if issue else None
    with urlopen(Request("https://api.github.com/repos/" + REPO + "/" + path, payload, headers),
                 timeout=20) as response:
        require(response.status == (201 if issue else 200))
        return json.loads(read_limit(response, 12 * MIB))


def tell(raw, api=github, today=None):
    rows = validate(raw)
    today = today or datetime.now(timezone.utc).date().isoformat()
    if not plan(rows, [], today):
        return
    history = []
    for page in range(1, 21):
        batch = api(f"issues?state=all&creator=github-actions%5Bbot%5D&per_page=100&page={page}")
        require(type(batch) is list and len(batch) <= 100)
        history.extend(batch)
        if len(batch) < 100:
            issue = plan(rows, history, today)
            if issue:
                api("issues", issue)
            return issue
    raise ValueError("incomplete issue history")


def versions(index):
    latest = index["dist-tags"]["latest"]
    require(exact(latest) and latest in index["versions"])
    alpha = max((v for v in index["versions"] if "-alpha." in v and exact(v)),
                key=lambda v: parse_version("codex-cli " + v))
    return list(dict.fromkeys([latest, alpha]))


def fetch(url, limit):
    require(url.startswith(REGISTRY))
    with urlopen(Request(url, headers={"Accept": "application/vnd.npm.install-v1+json"}), timeout=45) as response:
        require(response.status == 200 and response.url.startswith(REGISTRY))
        return read_limit(response, limit)


def unpack(blob, integrity, folder):
    require(integrity == "sha512-" + base64.b64encode(hashlib.sha512(blob).digest()).decode())
    # Never extract a supplied path, link, npm shim or installer.
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r|gz") as archive:
        for i, item in enumerate(archive):
            require(i < 500 and item.offset < 1024 * MIB)
            if re.fullmatch(r"package/vendor/x86_64-pc-windows-msvc/(?:bin/|codex/)?codex\.exe", item.name):
                require(item.isfile() and 0 < item.size <= 512 * MIB)
                data = read_limit(archive.extractfile(item), item.size)
                require(len(data) == item.size and data.startswith(b"MZ"))
                path = folder / "codex.exe"
                path.write_bytes(data)
                return path
    raise ValueError("no Windows executable")


def download(version, folder):
    meta = json.loads(fetch(REGISTRY + PACKAGE.replace("/", "%2f") + "/" + version, 4 * MIB))
    require(meta["name"] == PACKAGE and meta["version"] == version)
    dependency = meta.get("optionalDependencies", {}).get(NATIVE)
    if dependency:
        # npm alias for the platform build, or a separate native package at this exact version.
        if dependency == "npm:" + PACKAGE + "@" + version + "-win32-x64":
            name, tag = PACKAGE, version + "-win32-x64"
        else:
            require(dependency == version)
            name, tag = NATIVE, version
        meta = json.loads(fetch(REGISTRY + name.replace("/", "%2f") + "/" + tag, 4 * MIB))
        require(meta["name"] == name and meta["version"] == tag)
    dist = meta["dist"]
    return [str(unpack(fetch(dist["tarball"], 256 * MIB), dist["integrity"], folder))]


def environment(home):
    env = {k: os.environ[k] for k in ("SystemRoot", "WINDIR", "SystemDrive", "COMSPEC") if k in os.environ}
    env.update(HOME=str(home.parent), USERPROFILE=str(home.parent), CODEX_HOME=str(home),
               OTEL_SDK_DISABLED="true", TEMP=str(home.parent), TMP=str(home.parent))
    for key in ("APPDATA", "LOCALAPPDATA"):
        path = home.parent / key
        path.mkdir(exist_ok=True)
        env[key] = str(path)
    return env


LOGIN = re.compile(r"sign[ -]?in|log[ -]?in|authentication required|not authenticated", re.I)


def initialized(reply, home):
    if "error" in reply:
        return None if LOGIN.search(str(reply["error"])) else "changed"
    result = reply.get("result")
    if (not isinstance(result, dict) or result.get("platformOs") != "windows" or
            not isinstance(result.get("codexHome"), str) or
            Path(result.get("codexHome", "")).resolve() != home.resolve()):
        return "changed"
    return "ok"


def handshake(child, home, until):
    from _winapi import PeekNamedPipe
    from msvcrt import get_osfhandle

    def send(message):
        child.stdin.write(json.dumps(message).encode() + b"\n")
        child.stdin.flush()

    send({"method": "initialize", "id": 1, "params": {
        "clientInfo": {"name": "codex_auto_resume", "version": config.read_version(ROOT / config.PLUGIN_MANIFEST)},
        "capabilities": {"experimentalApi": True}}})
    pending = b""
    while time.monotonic() < until:
        if child.poll() is not None:
            return "gone"
        size = PeekNamedPipe(get_osfhandle(child.stdout.fileno()), 0)[0]
        if not size:
            time.sleep(.05)
            continue
        pending += os.read(child.stdout.fileno(), min(size, 65536))
        while b"\n" in pending:
            line, pending = pending.split(b"\n", 1)
            if len(line) > MIB:
                return "changed"
            reply = json.loads(line)
            if reply.get("id") != 1:
                continue
            answer = initialized(reply, home)
            if answer == "ok":
                send({"method": "initialized"})
            return answer
        if len(pending) > MIB:
            return "changed"
    raise TimeoutError


def run(argv, args, home, timeout):
    """Start suspended so even the first descendant dies when this call closes its job."""
    with ref26.tool_imports(advanced=True):
        from codex_auto_resume_advanced.codex.wmi_escape import (
            _kernel, _ExtendedLimits, CREATE_SUSPENDED, JOB_KILL_ON_CLOSE)
    server = "--stdio" in args
    if args[0] in ("app-server", "features"):
        argv = [*argv, *Backend(home, Path(argv[0]))._argv()[1:]]
    k = _kernel()
    job = k.CreateJobObjectW(None, None)
    if not job:
        raise OSError("job creation")
    try:
        limits = _ExtendedLimits()
        limits.basic.flags = JOB_KILL_ON_CLOSE
        require(k.SetInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits)))
        until = time.monotonic() + timeout
        with tempfile.TemporaryFile(dir=home.parent) as out, tempfile.TemporaryFile(dir=home.parent) as err:
            child = subprocess.Popen([*argv, *args], cwd=home.parent, env=environment(home),
                                     stdin=subprocess.PIPE if server else subprocess.DEVNULL,
                                     stdout=subprocess.PIPE if server else out, stderr=err,
                                     creationflags=subprocess.CREATE_NO_WINDOW | CREATE_SUSPENDED)
            try:
                handle = ctypes.c_void_p(int(child._handle))
                require(k.AssignProcessToJobObject(job, handle))
                require(ctypes.WinDLL("ntdll").NtResumeProcess(handle) == 0)
                if server:
                    answer = handshake(child, home, until)
                    child.stdin.close()
                code = child.wait(timeout=max(0, until - time.monotonic()))
                # NTSTATUS, crashes and security software are not CLI answers.
                require(0 <= code <= 255)
                err.seek(0)
                error = read_limit(err, MIB).decode("utf-8", "replace")
                if re.search("virus|malware|access (is )?denied|permission denied|quarantin", error, re.I):
                    raise PermissionError
                out.seek(0)
                return code, answer if server else read_limit(out, MIB).decode("utf-8"), error
            finally:
                k.CloseHandle(job)
                job = None
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=5)
                if server:
                    child.stdin.close()
                    child.stdout.close()
    finally:
        if job:
            k.CloseHandle(job)


def declares(text, flag):
    # car-codex/src/transport/output.rs accepts a Usage word or a declaration, never prose.
    for line in text.splitlines():
        line = line.lstrip()
        if line.startswith("Usage:"):
            if any(re.fullmatch(flag + r"(?:=.+)?", word.strip("[]")) for word in line[6:].split()):
                return True
        column = re.split(r"\t|  ", re.sub(r"^-.,\s*", "", line))[0].rstrip()
        if re.fullmatch(flag + r"(?:[ =]\[?<?(?!.*--)\w[\w-]*>?\]?)?", column):
            return True
    return False


def probe(argv, args, home, timeout):
    code, out, err = run(argv, args, home, timeout)
    if code and LOGIN.search(err + "\n" + (out or "")):
        return None, None, ""
    return code, out, err


def protocol(facts, argv, home):
    code, features, _ = probe(argv, auto.FEATURE_ARGUMENTS, home, 20)
    if code != 0:
        features = None
    until = time.monotonic() + auto.CHILD_SECONDS
    for experimental in (True, False):
        folder = home.parent / ("experimental" if experimental else "plain")
        folder.mkdir()
        args = [a for a in auto.SCHEMA_ARGUMENTS if experimental or a != "--experimental"]
        code, _, _ = probe(argv, [*args, str(folder)], home, until - time.monotonic())
        if code is None:
            return
        if not code:
            break
    path = folder / auto.SCHEMA_FILE
    if code or not path.is_file():
        facts["schema"] = "gone"
        return
    with path.open("rb") as stream:
        doc = json.loads(read_limit(stream, auto.SCHEMA_BYTES))
    client = auto._offered(doc, "ClientRequest")
    server = auto._offered(doc, "ServerRequest")
    if len(client) < auto.SANE_COUNT:
        facts["schema"] = "changed"
        return
    facts["schema"] = "ok"
    for key, row in ROWS.items():
        if row.params and row.params[0][0] not in client:
            continue
        result, missing = auto.judge_row(row, doc, client, server, features)
        if result != auto.AutoResult.UNKNOWN:
            facts[key] = "gone" if missing else "ok"


def storage(facts, home):
    if (home / "thread-writer-locks").is_dir():
        facts["locks"] = "ok"
    for role, tables in TABLES.items():
        path = newest_generation(home, role)
        if path is None:
            continue
        require(path.resolve().parent == home.resolve())
        facts[role + ".number"] = int(DB_KINDS[role][0].fullmatch(path.name)[1])
        db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, timeout=3)
        try:
            db.execute("PRAGMA trusted_schema=OFF")
            facts[role + ".journal"] = db.execute("PRAGMA journal_mode").fetchone()[0]
            for table, required in tables.items():
                fields = {row[1] for row in db.execute(f"PRAGMA table_info({table})")}
                facts[table] = "ok" if fields else "gone"
                if fields:
                    for field in required:
                        facts[table + "." + field] = "ok" if field in fields else "gone"
        finally:
            db.close()


def measure(argv, home):
    facts = dict.fromkeys(KEYS)
    home.mkdir()
    # The one server start gets an untouched home, before even --version.
    code, answer, _ = probe(argv, ["app-server", "--stdio"], home, 25)
    facts["handshake"] = answer if not code else "gone"
    storage(facts, home)
    code, line, _ = probe(argv, ["--version"], home, 10)
    if code is not None:
        facts["version"] = ("gone" if code or not line.strip() else
                            "ok" if parse_version(line) is not None else "changed")
    protocol(facts, argv, home)
    code, out, err = probe(argv, ["queue", "--help"], home, 20)
    if code is None:
        return facts
    facts["help.exit"] = code
    flags = tuple(flag[2:] for flag in REQUIRED_QUEUE_FLAGS) + ("remote",)
    def listed(stream):
        return any(declares(stream, "--" + flag) for flag in flags)
    stderr = not listed(out) and listed(err)
    facts["help.stream"] = "stderr" if stderr else "stdout" if out.strip() else "gone"
    if not code and (stderr or out.strip()):
        for flag in flags:
            facts["help." + flag] = "ok" if declares(err if stderr else out, "--" + flag) else "gone"
    return facts


def look(version, get=download):
    if version:
        require(exact(version))
        targets = [version]
    else:
        targets = versions(json.loads(fetch(REGISTRY + "@openai%2fcodex", 32 * MIB)))
    rows = []
    for target in targets:
        # A file of the package may still be held when the look is over; the runner takes the folder with it.
        with tempfile.TemporaryDirectory(dir=os.environ.get("RUNNER_TEMP"), ignore_cleanup_errors=True) as scratch:
            root = Path(scratch)
            argv = get(target, root)
            runs = []
            for i in range(2):
                folder = root / str(i)
                folder.mkdir()
                runs.append(measure(argv, folder / ".codex"))
            if runs[0] != runs[1]:
                print("Measurements disagreed. No report for this version.", file=sys.stderr)
            rows.append({"version": target, "runs": runs})
    return rows


def main(command):
    if command == "look":
        require(os.name == "nt" and os.environ.get("RUNNER_TEMP"))
        raw = json.dumps(look(os.environ.get("EXACT")), separators=(",", ":"))
        validate(raw)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
            print("report=" + raw, file=stream)
    elif command == "judge":
        rows = validate(sys.stdin.read(LIMIT + 1))
        print(json.dumps(plan(rows, [], datetime.now(timezone.utc).date().isoformat()), indent=2))
    elif command == "tell":
        print("Opened one issue." if tell(os.environ["REPORT"]) else "Nothing new to file.")
    else:
        raise ValueError("expected look, judge or tell")


if __name__ == "__main__":
    try:
        main(sys.argv[1])
    except Exception as error:
        # A child, registry or GitHub error may contain arbitrary text. The lines of this file it came through do not.
        lines = [str(step.lineno) for step in traceback.extract_tb(error.__traceback__) if step.filename == __file__]
        print("Codex check stopped:", type(error).__name__, "at line", " > ".join(lines), file=sys.stderr)
        sys.exit(1)
