# Compare Windows releases

On a quiet Windows PC, use Python 3.13 or newer and unpack each trusted release
into its own directory. For example, from the repository root in PowerShell:

```powershell
python -B tests/measure/versions.py --out C:/bench/versions `
  --release v0.6.26,standard,C:/bench/026-standard `
  --release v0.6.29,standard,C:/bench/029-standard `
  --release v0.6.30-beta,advanced,C:/bench/030-advanced `
  --zip v0.6.26,standard,C:/bench/026-standard.zip
```

Repeat the artifact options per release and edition. Use `--setup` for the
published standalone Setup EXE if it is stored under another name. Use `--installed`
for a separately prepared scratch installation. Otherwise the tool counts the
unpacked payload and labels it as such. It never runs Setup. The report contains
one JSON file and one Markdown table. Each row includes the Windows build and CPU
model. Measurements use 15 runs per combination by default, reversing release
order on alternate rounds. Quartiles use inclusive linear interpolation.

Each release gets its own equivalent synthetic Codex homes with 200 and 5,000
conversations. Commands use fresh product homes. The watcher runs in the
foreground for both `run --once` and the resident measurement. The guarded one
look exercises the compatibility path with the synthetic databases and no
engine. The first CPU interval begins at watcher readiness, and the second
runs from 60 to 300 seconds.
The resident portion takes about 2½ hours per release and edition. The watcher
uses its normal poll interval with real Codex and Windows actions disabled.

The tool records unsupported CLI switches with zero samples. The Python tag
uses its bundled interpreter behind the reference guard and reports text
`status` when JSON status is unavailable. Native releases use JSON
`bridge status` as the separately labeled fallback. A successful `--version`
must actually return a version string.

For v0.6.29 and this tree, build the `car-window` release example `opening`
from the matching source (`cargo build --release -p car-window --example opening`)
and supply the resulting `opening.exe` with
`--opening VERSION,EDITION,FILE` under the GUI-lock runner. The example draws
offscreen against recorded replies, reports time through the full snapshot
drawing, and reads private bytes after its redraw loop. Its data is independent
of the conversation counts and uses the shared Dashboard without edition-specific
pages. The older C# releases have rendering tests, with no equivalent release
opening probe.

Use `--smoke` with both release build directories to check the runner quickly.
Smoke reports use two small fixtures, short waits and no opening probe.
