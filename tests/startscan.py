"""Every place that starts a program, and the marks of a start that security programs stop (issue #80).

A behaviour shield does not read a program, it reads what the program does: a start out of the temporary folder, a program
that starts itself again, cmd.exe, PowerShell with a policy bypass or with a script on its line, PowerShell that goes to the
network, a compiler, a start through WMI. This reads the shipped sources for the places that start anything and says which of
those marks each one carries. test_program_starts holds them to a written list, so none is added without its reason. A second start in one place shows as `start x2`.

What it cannot see: a path that comes in as an argument. Such a place is listed all the same, as a start, and its reason
says where the program lies. Not a test module.
"""
from __future__ import annotations

from collections import Counter
import re

import rustscan

DEV_ONLY = {"car-harness"}
_STARTS = {"CreateProcessW", "CreateProcessAsUserW", "ShellExecuteW", "ShellExecuteExW", "ShellExecute"}
_LOOK = re.compile(r"Spawn|CreateProcess|ShellExecute|\bwmi\b|\bpwsh\b")
_POWERSHELL = {"argv", "script_argv", "run", "Run", "Switches", "file_form"}
_HELPER = re.compile(r"(?i)(?:^|\\)(powershell|pwsh|cmd|ping|waitfor|timeout|wscript|cscript|mshta|rundll32|regsvr32|schtasks|csc|certutil"
                     r"|curl|bitsadmin|reg|msiexec|wmic|sc|taskkill|explorer)\.exe$")


def _path(tokens, i) -> str:
    """The name after `x::` where token `i` is that x, or ``."""
    after = tokens[i + 1:i + 4]
    return after[2].text if len(after) == 3 and after[0].text == after[1].text == ":" else ""


def rust_starts(tree, workspace: str, only=None) -> dict[str, frozenset]:
    """`crate file function` of each shipped function that starts a program or writes a PowerShell line, with its marks; `only`
    limits it to named crates."""
    out = {}
    skipped = set().union(*(tree.test_files(folder) for crate, folder in tree.crates(workspace).items() if not only or crate in only))
    for crate, rel, src in tree.product(workspace, only, _LOOK):
        if crate in DEV_ONLY or rel in skipped:
            continue
        starts, marks = Counter(), {}
        for i, token in enumerate(src.tokens):
            place, mark = src.qualified(i) or "(item)", None
            if token.kind == "str":
                if token.text == "Win32_Process":
                    starts[place] += 1
                    mark = "wmi"
                helper = _HELPER.search(token.text)
                mark = mark or helper and helper[1].lower().replace("pwsh", "powershell")
            elif token.kind != "id":
                continue
            elif token.text == "Spawn" and _path(src.tokens, i) in ("new", "install_cmd"):
                starts[place] += 1
                mark = "cmd" if _path(src.tokens, i) == "install_cmd" else None
            elif token.text in _STARTS and src.tokens[i + 1].text == "(":
                starts[place] += 1
            elif token.text == "pwsh" and place != "(item)" and _path(src.tokens, i) in _POWERSHELL:
                starts[place] += _path(src.tokens, i) in ("argv", "script_argv", "run")
                mark = "powershell"
            elif token.text == "wmi" and _path(src.tokens, i).islower() and place != "(item)":
                starts[place] += 1
                mark = "wmi"
            elif token.text == "current_exe":
                mark = "itself"
            elif token.text == "temp_dir" or token.text == "setup" and _path(src.tokens, i) == "temp":
                mark = "temp"
            if mark:
                marks.setdefault(place, set()).add(mark)
        for place, times in starts.items():
            where = "%s %s %s" % (crate, rel.split("/src/", 1)[-1], place)
            out[where] = frozenset(marks.get(place, set()) | ({"start x%d" % times} if times > 1 else set()))
    if not out:
        raise rustscan.ScanError("no start of a program was found in the %s workspace" % workspace)
    return out


_COMMENT = re.compile(r"(?s)<#.*?#>")
_RUN = re.compile(r"(?:^|[\s(=;{|])&\s*(\$\w+(?::\w+)?|\(|'[^']*'|\"[^\"]*\")")
_SCRIPT = (("start", re.compile(r"(?i)\bStart-Process\b|\bsaps\b|\bProcessStartInfo\b|Process\]::Start\b")),
           ("wmi", re.compile(r"(?i)-MethodName\s+Create\b|\bwmiclass\b|\bInvoke-WmiMethod\b")),
           ("compile", re.compile(r"(?i)\bAdd-Type\b(?!.*-AssemblyName)|\bCodeDom\b")),
           ("powershell", re.compile(r"(?i)powershell\.exe")),
           ("bypass", re.compile(r"(?i)-ExecutionPolicy\s+(?:Bypass|Unrestricted)")),
           ("encoded", re.compile(r"(?i)\s-e(?:c|nc)?\s+[$A-Z]|EncodedCommand|\bInvoke-Expression\b|\biex\b")),
           ("network", re.compile(r"(?i)\bInvoke-(?:Web|Rest)\w+|\bNet\.(?:WebRequest|WebClient|Http)\b|\bStart-BitsTransfer\b")),
           ("temp", re.compile(r"(?i)GetTempPath|\$env:TE?MP\b")))


def script_starts(text: str) -> dict[str, frozenset]:
    """The functions of a PowerShell script (`(script)` outside one) that carry a mark, with the marks. `& $name` is `run
    $name`: a program, or a block of the script itself."""
    text = _COMMENT.sub(lambda found: "\n" * found[0].count("\n"), text.replace("\r\n", "\n"))
    out, place, times = {}, "(script)", Counter()
    for line in text.split("\n"):
        opened = re.match(r"function\s+([\w-]+)", line)
        if opened:
            place = opened[1]
        said = line.strip()
        if said and not said.startswith("#"):
            marks = {name for name, pattern in _SCRIPT if pattern.search(line)}
            marks |= {"run " + found[1] for found in _RUN.finditer(line)}
            if marks:
                out.setdefault(place, set()).update(marks)
                times.update((place, mark) for mark in marks if mark in ("start", "wmi", "compile"))
        if line.startswith("}"):
            place = "(script)"
    for (name, mark), count in times.items():
        if count > 1:
            out[name].add("%s x%d" % (mark, count))
    # A folder named in the temporary folder is no start.
    return {name: frozenset(marks) for name, marks in out.items() if marks - {"temp"}}


def batch_starts(text: str) -> frozenset:
    """The programs a batch file starts, and whether PowerShell's policy is bypassed."""
    lines = [line for line in text.replace("\r\n", "\n").split("\n") if not re.match(r"(?i)\s*(?:rem\b|::)", line)]
    text = "\n".join(lines)
    return frozenset({name.lower() for name in re.findall(r"(?i)([\w-]+)\.(?:exe|com)\b", text)} |
                     ({"bypass"} if re.search(r"(?i)-ExecutionPolicy\s+Bypass", text) else set()))


def differences(found: dict[str, frozenset], listed: dict[str, tuple]) -> list[str]:
    """What differs between the starts there are and the written list `{place: (marks, reason)}`; marks is a string of words
    parted by commas."""
    out = []
    for place in sorted(found.keys() - listed.keys()):
        out.append("%s starts a program (%s) and is not on the list. Is it needed? A start a security program minds can stop "
                   "the product (issue #80). If it is, write its row: what starts, from which folder, how often, and why"
                   % (place, ", ".join(sorted(found[place])) or "no mark"))
    for place in sorted(listed.keys() - found.keys()):
        out.append("%s starts nothing now: take its row off the list" % place)
    for place in sorted(found.keys() & listed.keys()):
        marks, reason = listed[place]
        marks = frozenset(filter(None, (mark.strip() for mark in marks.split(","))))
        if marks != found[place]:
            out.append("%s carries the marks (%s), the list says (%s): write why it needs them"
                       % (place, ", ".join(sorted(found[place])), ", ".join(sorted(marks))))
        if len(reason.split()) < 4:
            out.append("%s has no reason on the list" % place)
    return out
