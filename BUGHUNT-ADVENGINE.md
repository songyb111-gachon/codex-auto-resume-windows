# Advanced engine correctness review

Ten failures reproduced on b8603e708. Nine affect visible decisions and one concerns
a partial reply. Three additional risks remain unconfirmed. All ten tests are ignored by
default, verified by running both targets without the ignored selector.

## Findings

Run from the worktree root in PowerShell. Each finding identifies the command and test.
The tests are ignored during normal runs. All references to Python are source comparisons
with tag v0.6.26 in advanced/src/codex_auto_resume_advanced.

```powershell
$env:CARGO_NET_OFFLINE = 'true'
# U  advanced/rust/crates/car-adv/src/engine/bughunt_adve.rs
cargo test -j 2 --manifest-path advanced/rust/Cargo.toml -p car-adv --lib bughunt_adve -- --ignored --test-threads=1
# I  advanced/rust/crates/car-adv/tests/bughunt_adve.rs
cargo test -j 2 --manifest-path advanced/rust/Cargo.toml -p car-adv --test bughunt_adve -- --ignored --test-threads=1
```

### ADVE-1 · a person sees it · A missing turn satisfies the power condition

- `engine/powertasks.rs:467-472,494-498,515-518`. After a cancelled recovery, the turn history can return
  no row. The task is counted as failed. With failures counted and interruptions excluded the
  result is `met`, even though the ending is unknown. This can let a sleep or shutdown countdown
  proceed if the other core conditions pass. EDITIONS.md:1568-1573 promises to wait on unreadable data.
- U `missing_turn_cannot_authorize_power_after_cancelled_recovery` failed with `met` instead of
  `unknown`. Tested through the task decision only. No power action was invoked.
- Python has the same fallback at engine/powertasks.py:180.

### ADVE-2 · latent · A missing expiry passes the banked reset check

- `codex/credits.rs:43-47,75-91` treats a missing `expiresAt` like an explicit JSON null.
  With one available credit and no expiry field the result says the expiry is known and
  gives no date. That passes the expiry guard at `engine/credits.rs:627-630` for an otherwise
  eligible automatic spend. EDITIONS.md:909-911,932-934 requires a readable expiry.
- U `missing_expiry_is_not_an_explicit_nonexpiring_credit` failed with `expiry_known=true`.
  The test parses a partial reply and makes no spend. A deliberately capped list is a separate case.
- Python also collapses the missing field into None at codex/credits.py:52,72.

### ADVE-3 · a person sees it · Start right after a reset still starts after it is switched off

- `engine/anchor.rs:1665-1668,1769-1772,1833-1876`. A first idle reading saves the occasion.
  If the person turns off Start right after a reset before the second reading, the pending
  occasion bypasses option selection. Even with no start times selected it starts a request
  and can use tokens and fix the next reset time (EDITIONS.md:1580-1592).
- I `disabling_after_reset_between_idle_reads_cancels_the_request` failed. The Dashboard
  option persisted as Off, yet the scripted request began after the second reading 25 seconds later.
- Python also takes the pending occasion without rereading its switch in engine/anchor.py:587-607.

### ADVE-4 · a person sees it · An obsolete usage stop can still wake the PC

- `state/arming.rs:324-337` ends continuations when Stop near a limit is turned off, but clears
  the meter only when the meter itself goes off. Its next reading can retain the pause mark
  (`state/meter.rs:99-103`). `engine/wake.rs:224-230` counts that mark without checking whether
  Stop near a limit is still on. With no other work waiting, a sleeping laptop can still wake
  two minutes before the old reset (EDITIONS.md:253-260).
- I `disabling_usage_stop_removes_the_only_reason_to_wake` failed. The simulated timer remained
  set at 1800003480 on the next tick. The test changes the armed set through the test seam
  and keeps the meter on. No Windows wake timer was set.
- Python also checks the mark without the switch at engine/wake.py:135-138. Its state/arming.py:162
  clears the meter when the meter itself goes off.

### ADVE-5 · a person sees it · A temporary read failure defeats the Agents window check on retry

- `runtime/agent_host.rs:42-60,80-85` caches an inconclusive rollout read by file length
  and modification time. Releasing a file lock changes neither. Even when the file now identifies
  the Agents window, `codex/session.rs:488-504` lets a recovery send thread/resume to its own server.
  This can fail outside VS Code and contradicts EDITIONS.md:1141-1144.
- U `agents_window_is_recognized_once_an_exclusive_reader_leaves` failed. After releasing the
  exclusive handle, a direct read returned true. The session reached the missing pipe
  (`protocol_unavailable`) instead of refusing before the write. No process was started.
- The Agents window restriction is new since v0.6.28. Python v0.6.26 had no such check.

### ADVE-6 · a person sees it · Restart can repeat a continuation whose answer is late

- `engine/usagestop.rs:695-725,254-268`. An unanswered ordinary after-reset start leaves the
  continuation waiting and puts the retry delay only in memory. A restarted watcher can write
  the same continuation again before the first turn appears in history. This is the ordinary
  continuation path. A carried reset message has a separate persistent doubt marker at lines
  830-843. EDITIONS.md:1488-1491 promises one continuation.
- I `a_restart_does_not_resend_an_unconfirmed_after_reset_start` failed. Recreating UsageStop
  against the same SQLite state one second after an unconfirmed write yielded two permitted
  IPC starts with identical text and marker. The test observes writes, not two executed turns.
- Python keeps the same process-local backoff at engine/usagestop.py:138,383-388.

### ADVE-7 · a person sees it · A conversation switched off before dispatch still gets stopped

- `engine/usagestop.rs:378-389,1000-1011,325-345,403-408`. The watcher collects enabled
  conversations at tick time. If a person turns one off before the errand runs, it still
  interrupts the saved turn. The general errand guard receives no conversation ID.
  EDITIONS.md:1478-1481 limits the action to switched-on conversations.
- I `the_stop_skips_a_conversation_switched_off_before_the_errand` failed with one permitted
  IPC stop after the view changed to disabled.
- Python also reuses the saved targets at engine/usagestop.py:103-119,206-214.

### ADVE-8 · a person sees it · One failed turn lookup silently loses the stop for the window

- `engine/usage.rs:1678-1693` marks the hold before `engine/usagestop.rs:1002-1009`
  enumerates running turns. A failed read becomes an empty list. The mark prevents a fresh
  enumeration on later ticks. Work can keep consuming usage while continuations are held,
  without the promised failure notice (EDITIONS.md:1484-1486).
- I `an_unreadable_running_list_does_not_silently_consume_the_stop` failed. The hold was active,
  the scripted turn list recovered 30 seconds later, but the two ticks produced only the
  first lookup, no stop and no notice.
- Python also consumes the mark before catching the lookup error at engine/usagestop.py:166-178.

### ADVE-9 · a person sees it · Restart allows another account switch for the same recovery

- `engine/autoswitch.rs:149-157,621-640,675-690`. The set of waiting interruptions that already
  caused an attempt is kept only on the AutoSwitch object. If the watcher restarts before the
  wait clears, the same set can cause another app close and account change even with the
  attempt ledger intact. EDITIONS.md:1751-1753 promises one try per set.
- I `a_watcher_restart_does_not_switch_twice_for_the_same_wait` failed with two switch requests
  instead of one. Two fresh objects saw the same interruption a minute apart. The scripted
  candidates differ and the first switch reports success.
- Python also remembers only the current instance's episode in engine/autoswitch.py:127,284-287.

### ADVE-10 · a person sees it · Correcting a fast clock reopens the daily switch allowance

- `engine/autoswitch.rs:412-420,432-453,641-648`. Attempts later than the corrected clock
  are excluded from the rolling count. The next successful switch also replaces the ledger
  without those entries. A person who corrects the clock can get more than the promised
  ten automatic switches in a day (EDITIONS.md:1751-1752).
- I `setting_the_clock_back_does_not_reopen_the_ten_switch_allowance` failed with one more
  switch request after ten attempts spaced six minutes apart and a one-hour clock correction.
  Both account tests replace the account operations and use simulated time.
- Python makes the same nonnegative-age check at engine/autoswitch.py:248,253.

## Suspected

- `engine/credits.rs:480-484,571-592,702-725,775-780`. The waiting recovery is checked
  before a possibly slow detailed read. If the last recovery is cancelled during that call,
  I did not see another check of the waiting set at submission. I did not reproduce the
  cancellation interleaving with the real store transaction and a scripted session.
- `engine/autoswitch.rs:607-619,648-675,274-294`. A lengthy search for an account with room
  can outlast the wait that justified it. The restart checks idle and busy again, but
  `codex/restart.rs:247-274` can report no conflict even when the waiting set is empty.
  The account tests replace candidate selection and cannot confirm a cancellation during it.
- `codex/ipc.rs:230-239,256-263,334-341`. The remaining request time is passed separately to
  every partial read, including the body after the header. A slow fragmented frame could
  exceed the request deadline. I did not exercise a Windows pipe delivering partial frames.

## Coverage and limits

Review order by exposure and consequence, starting at plug.rs and runtime/tick.rs.
Paths are relative to advanced/rust/crates/car-adv/src unless qualified.

1. Automatic sends and stops on active conversations. Follow engine/usagestop.rs, parallel.rs,
   keepgoing.rs and promptqueue.rs through their guards and delivery.
2. Irreversible or costly actions. Follow engine/powertasks.rs, autoswitch.rs, credits.rs
   and earlyreset.rs through the decision, saved state and last check.
3. Reset messages and wake timers, then compaction, goals, approvals and session routing.

Read the prior CORE, CONTROL and INSTALL findings and exclusions. Compared the changed paths
with 8afc5b77d, including the session holder, new Agent Host checks and stored attempt stamps.
Compared the relevant decisions with Python by source and with docs/EDITIONS.md and H14 in
docs/STANDARDS.md. ADVE-5 concerns the new Agents window behavior. The other nine behaviors
are shared with the reference.

Ran U and I with ignored tests selected, including a second run together. All three unit
and seven integration assertions failed as described. The tests exercise the power decision,
credit parser, two idle readings, wake timer, file lock and session refusal, stop dispatch,
after-reset restart, account selection frequency and clock correction. They use scratch
storage, mock replies and simulated time. Restarts recreate the capability against retained
state. No actual power, account, queue or network action was attempted.

Source review also covered off, shadow and tend dispatch, P8 before and after core recovery,
the general errand guard, the P12 worker choice and worker fallback, waiting record holds,
the reset message handoff to a stopped turn, prompt scheduling and catch-up, keep-going plan
and progress checks, account candidate ranking and interrupted swaps, goal activation,
compaction admission, stop hook claims, approval refusals and session routing.

I did not run a real watcher, Codex process, desktop, account switch, sleep transition,
full suite or multi-day soak. I did not reproduce concurrent worker races, a damaged or busy
SQLite database, actual crash recovery, DST or long and non-ASCII paths. I sampled rather
than exhaustively testing compaction, goals, hooks, approvals, task following, prompt queues
and capability combinations. No product behavior was changed.
