"""Native Dashboard bridge field checks. Compound receivers have one entry
for each shape they can receive. A new receiver needs a contract here.
"""
from pathlib import Path
import re

from codex_auto_resume.control import wire

ROOT = Path(__file__).resolve().parents[1]
WINDOW = ROOT / "src/rust/crates/car-window/src"
WIRE = ROOT / "src/rust/crates/car-surface/src/wire"

# Accessors on JSON objects, including nested result objects. Ignore the
# test-only modules. The test fixtures themselves are not bridge clients.
GET = re.compile(
    r'\b(?:text|yes|items|object|number|list|integer|int|string|value|flag|array)'
    r'\(\s*&?([\w.]+),\s*("[\w.-]+"|\w+)\s*\)'
    r'|\b([\w.]+)\.(?:get|contains_key|shift_remove)\("([\w.-]+)"\)')
DYNAMIC = {
    # dialog_cases reads the requested fixture group in tests/data/version_dialog.json.
    "versions/parse": "data.key",
    # Sum or display columns, selected from tables by the caller.
    "data": "w.strings.key", "display": "m.k", "own_report": "l.key row.k", "statistics": "outcomes.k map.k stats.k m.k",
    "timeline": "result.k", "actions/notes": "r.k", "actions/table": "m.field",
    "compat/model": "m.field v.k", "diagnostics/health": "m.key check.key",
    "overview/model": "m.key", "pending/explain": "g.k",
    # Unit, translation, field or model keys supplied by the settings schema.
    "settings/advanced": "m.values.n seconds.value choices.timing",
    "settings/model": "self.schema.name self.values.name keys.v settings.n labels.v m.lang m.key", "settings/own": "c.k n.current",
    "settings/power": "armed.key", "settings/rows": "m.values.n l.id",
    "tools/message": "map.thread", "versions/words": "m.k",
}
# Module, receiver(s), bridge commands, optional typed contract | object paths.
# A dot denotes the reply itself. Scope keys to their objects: a field in a
# pending row cannot satisfy a read from the watcher in the same response.
SHAPES = """
actions m dashboard,pending-all,history,settings,retry-now,demo | . settings pending[] history[] result.pending result.history
actions r,r.row dashboard,pending-all,history PendingRow | pending[] history[] result.pending result.history
actions result dashboard,settings,retry-now,release-hold | result
actions s dashboard,settings,retry-now,release-hold | .
actions/notes c,check dashboard,history,pending-all,cancel,cancel-all,postpone,thread-enabled,retry-now,release-hold,reset-budget,rescan,once-words,thread-tier | result.usage_check
actions/notes r dashboard,history,pending-all,cancel,cancel-all,postpone,thread-enabled,retry-now,release-hold,reset-budget,rescan,once-words,thread-tier | result
actions/notes row dashboard,history,pending-all,cancel,cancel-all,postpone,thread-enabled,retry-now,release-hold,reset-budget,rescan,once-words,thread-tier | pending[] history[]
actions/table m,r dashboard,history,pending-all PendingRow | pending[] history[] result.pending result.history
app/arrival m statistics | .
app/arrival o statistics | result.outcomes
app/arrival r statistics | result
app/preferences map settings | settings
pending/render row dashboard PendingRow | pending[] history[] result.pending result.history
settings/render m check-setting | .
tools/render m preview-continuation | result
page/edition m,reply dashboard,settings,update,check-setting | .
app/replacement map settings | settings
compat m compatibility,compat-refresh,compat-import | . result compatibility
compat v,self.view compatibility,compat-refresh,compat-import | compatibility result.compatibility
maintenance m stop-watcher,status,compatibility | . result status
timeline m timeline TimelineEvent | result.events[] result.receipts[]
timeline row dashboard,history PendingRow | pending[] history[] result.pending result.history
compat/model checks compatibility,compat-refresh | compatibility.checks
compat/model data compatibility,compat-refresh | compatibility.data
compat/model local compatibility,compat-refresh | compatibility.local
compat/model m compatibility,compat-refresh | compatibility.local compatibility.reported
compat/model part compatibility,compat-refresh | compatibility.capabilities.*
compat/model reported compatibility,compat-refresh | compatibility.reported
compat/model v,view compatibility,compat-refresh | compatibility
data m dashboard,statistics | . result
data/demo result demo | result
diagnostics m plugin-copy,state-access,host-app | .
diagnostics/health check dashboard SelfCheck | status.watcher.self_check
diagnostics/health details,watcher dashboard WatcherView | status.watcher
diagnostics/health error dashboard,plugin-copy,state-access,host-app | status.watcher.self_check.unknown_error
diagnostics/health m dashboard,plugin-copy,state-access,host-app | result
diagnostics/health o dashboard,plugin-copy,state-access,host-app | result.bridge result.watcher
diagnostics/health status dashboard,status StatusSnapshot | status
display m dashboard,statistics | week result history[] pending[]
display reading dashboard,statistics | status.watcher.usage
display row dashboard,statistics | pending[] history[]
display w dashboard,statistics | status.watcher status.watcher.usage.windows[]
display status dashboard,status StatusSnapshot | status
hero check dashboard SelfCheck | status.watcher.self_check
history r history,dashboard,demo PendingRow | pending[] history[] result.pending result.history
history/model m history,dashboard,demo PendingRow | pending[] history[] result.pending result.history
overview m enabled,dashboard | .
overview r enabled,dashboard | result
overview status dashboard,status StatusSnapshot | status
overview/model m statistics,dashboard | week result history[] pending[]
overview/model o statistics,dashboard | week.outcomes result.outcomes
overview/model status dashboard,status StatusSnapshot | status
overview/model watcher dashboard WatcherView | status.watcher
own_report e own-report | result.engine
own_report l own-report | result.left_out
own_report m own-report | result
own_report row own-report | result.versions[]
pending m,r dashboard,pending-all,demo PendingRow | pending[] history[] result.pending result.history
pending/explain c dashboard,pending-all | pending[].gates
pending/explain m dashboard,pending-all | status.watcher.usage.windows[] status status.watcher
pending/explain r dashboard,pending-all | pending[]
pending/explain usage dashboard,pending-all | status.watcher.usage
pending/menu r dashboard,pending-all PendingRow | pending[] history[] result.pending result.history
prompts m start-watcher | result
prompts map start-watcher | .
settings/advanced f describe SchemaField | schema[]
settings/advanced m settings | settings
settings/continuation f describe SchemaField | schema[]
settings/continuation m settings | settings
settings/continuation result preview-continuation | result
settings/general f describe SchemaField | schema[]
settings/homes h,home home-suggestion,settings,status,dashboard,home-dismiss | status.codex_homes.homes[]
settings/homes m home-suggestion,settings,status,dashboard,home-dismiss | .
settings/homes r home-suggestion,settings,status,dashboard,home-dismiss | result
settings/homes s home-suggestion,settings,status,dashboard,home-dismiss | settings
settings/homes status home-suggestion,settings,status,dashboard,home-dismiss | status
settings/homes v home-suggestion,settings,status,dashboard,home-dismiss | status.codex_homes
settings/input f describe SchemaField | schema[]
settings/input self.model.values settings | settings
settings/model f,field describe SchemaField | schema[]
settings/model self,self.values settings | settings
settings/model status status StatusSnapshot | status
settings/own c describe OwnValue | schema[].custom
settings/own f describe SchemaField | schema[]
settings/own n describe | schema[].custom.named
settings/own o check-setting | .
settings/own r check-setting | result
settings/power armed power-action,power-arm,power-disarm,status,check-setting | result.view.armed status.power_action.armed
settings/power last power-action,power-arm,power-disarm,status,check-setting | status.power_action.last result.view.last
settings/power m power-action,power-arm,power-disarm,status,check-setting | result.actions[] status.power_action.shown result.view.shown .
settings/power options,result power-action,power-arm,power-disarm,status,check-setting | result
settings/power s power-action,power-arm,power-disarm,status,check-setting | result.armed status.power_action.shown result.view.shown
settings/power self.view power-action,power-arm,power-disarm,status,check-setting | result.view status.power_action
settings/power status power-action,power-arm,power-disarm,status,check-setting | status
settings/rows f describe SchemaField | schema[]
settings/save m,r describe,defaults,settings,update,startup,status | .
settings/save m.baseline,m.values describe,defaults,settings,update,startup,status | settings
statistics outcomes statistics | result.outcomes
statistics stats statistics | result
tools/log l logs | result.lines[]
tools/log m logs | result
tools/message m demo,conversation-message,preview-continuation,settings,dashboard,pending-all,once-words | result settings
tools/message r demo,conversation-message,preview-continuation,settings,dashboard,pending-all,once-words | result
tools/message row demo,conversation-message,preview-continuation,settings,dashboard,pending-all,once-words | pending[] result.pending result.history
tools/mod m demo,logs,dashboard,pending-all,conversation-message,once-words,own-report | result .
tools/mod r demo,logs,dashboard,pending-all,conversation-message,once-words,own-report | result
tools/mod row demo,logs,dashboard,pending-all,conversation-message,once-words,own-report | pending[] result.pending result.history
tools/report m own-report,detection-check | result
versions/words m status,dashboard | .
versions/words status status,dashboard | status
"""
SOURCES = {}
PATHS = {}
for line in SHAPES.strip().splitlines():
    source, paths = line.split("|")
    module, variables, commands, *typed = source.split()
    for variable in variables.split(","):
        SOURCES[module, variable] = commands.split(","), [getattr(wire, t) for t in typed]
        PATHS[module, variable] = paths.split()


def reads():
    for path in sorted(WINDOW.rglob("*.rs")):
        module = path.relative_to(WINDOW).with_suffix("").as_posix()
        if (re.search(r"(?:^|/|_)tests?(?:/|_|$)|(?:^|/)(?:audit|render_job)(?:/|$)", module)
                or module in ("settings/hunt", "settings/interaction")):
            continue
        source = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests {")[0]
        for match in GET.finditer(source):
            if match[1]:
                yield module, match[1], match[2].strip('"'), not match[2].startswith('"')
            else:
                yield module, match[3], match[4], False


# These are not standard bridge replies. The manifest is a local file,
# and the edition contributes its own commands and result envelope.
LOCAL = {
    ("app/preferences", "manifest"): {"version"},
    ("page/edition", "args"): {"text", "thread_id"},
    ("page/edition", "result"): {"thread_id", "words", "done"},
    ("page/edition", "r"): {"done", "refusal"},
    # A test of its own beside the code.
    ("data/heard", "shown"): {"app"},
}

# Only absent on the recorded inputs. Keep each exception tied to a
# particular receiver, and fail if a new golden makes it unnecessary.
ABSENT = {
    # Rows composed by the window and the edition.
    "actions r through", "actions m row_kind", "actions/table m demo", "actions/table m row_key",
    "history/model m row_kind", "pending/explain r row_said",
    # Live rescan results and their usage reading.
    "actions/notes c at", "actions/notes c read", "actions/notes c source",
    "actions/notes check at", "actions/notes check continued",
    "actions/notes check lifted", "actions/notes check read", "actions/notes check why",
    # Said only where a sent message is still being taken back, or a usage limit could not be written down.
    "actions/notes r withdrawing", "actions/notes r usage_not_written",
    "pending/explain c source",
    # Runtime and failure details absent on healthy golden snapshots.
    "compat/model local state", "diagnostics/health error code",
    "compat/model checks protocol_queue_add_method", "data m recent",
    "diagnostics/health check blocked", "diagnostics/health check unknown_error",
    "diagnostics/health check all_wait", "hero check all_wait",
    "diagnostics/health check unknown_label", "diagnostics/health details memory_now",
    "diagnostics/health error count", "diagnostics/health m text",
    "hero check blocked", "settings/power self.view unreadable",
}
EXTRA = {
    # Native extensions of Python's typed views.
    "actions r through",
    "actions/table m demo", "actions/table m row_key", "history r demo",
    "history/model m demo", "history/model m row_kind", "pending m demo",
    "diagnostics/health check all_wait", "hero check all_wait",
    "diagnostics/health check unknown_label", "diagnostics/health details memory_now",
    "timeline m kind",
}
