# MQR runbook - the queue route's one proof (NU11, v0.6.27 beta.3)

For the measurement session ("PC 측정 및 제어"), run on this machine against the **advanced edition built from the
beta.3 candidate** and the running **Codex desktop app**, on a **throwaway conversation only**. It is written in the
sections of `outputs/plans/v0611-sources/measure_runbook.md` (**Pre** = precondition; **Run** = the command; **App** =
what to do in the Codex app; **See** = what to observe; **Record** = the verdict and how), and it is the "MQR" section
NU11-13-DESIGN 1.6 says to add there: the main session copies it into that file; this file is the text.

MQR answers one question, once, as release evidence: does **core's own** App Server send (`Backend::send_within` on the
second route) and core's own `delete_queue` do what the route's design rests on, on the Codex in force. It is **not** a
runtime switch: nothing reads its record at run time, no capability rests on it, and no UNMEASURED or MEASUREMENT_FAILED
warning can come of it (the statement test in `src/advanced/rust/crates/car-adv/tests/nu11p_mqr.rs` holds that). A PASS lets the
later seat nu11e apply NU11's STANDARDS amendment; a FAIL keeps the second route off (`SECOND_ROUTE`, compiled OFF in
beta.3) and goes to the maintainer. Agents never run this; the measurement session does.

---

## MQR - core's App Server send and delete on the queue  *(probe decides - three runs, no completion)*

- **Pre:**
  - The beta.3 advanced candidate's `codex-auto-resume-advanced` (Rust) is installed or runnable from the checkout, and
    the evidence folder is the checkout's `docs/evidence/live/` (the record is written there, as every measurement's).
  - The Codex app is installed and running, signed in to the maintainer's own account; the engine in force is the one the
    record will name (`codex_version`). The probe forces core's App Server route whatever `codex queue` still offers, so
    it measures on an engine that still has the flags too; the one it exists for is an engine whose `codex queue` no
    longer does. Re-run for each engine (the record is tied to its Codex version, and so is the carry).
  - **A throwaway conversation** in the Codex app whose id you can copy - never a real one. Its id is passed to the
    probe and used in the calls; the record keeps only `thread_given: true`.
  - **The maintainer's yes** for the throwaway conversation's small real turns: each run queues one short message ("Reply
    with the single word: ok.", with a marker line) that the app runs as a turn, and a refused add to a conversation
    that does not exist. A few tokens of the maintainer's own plan; **never a credit** (a reset credit is `mr`'s alone and is
    not touched). The probe refuses a Codex home that is not under the temporary folder unless the yes switch (the
    bridge's `may_spend`, as the maintainer's yes) is given with it; the bridge process itself runs on a **scratch home**, as
    for every measurement.
  - No other measurement is running on the same throwaway, and nothing of the maintainer's is queued in it.

- **Run:** the bridge's `measure` command with measurement `mqr`, thread = the throwaway id, and the yes switch
  (`Measure mqr <throwaway-thread-uuid>` with the yes, in the measurement session's own way of calling the bridge; one
  call with a long timeout, about 10 minutes each). **One run does R5, R4 and ONE conversation step, chosen by what it
  finds**; the three steps need three states of the app, so the record of the same Codex carries the other steps'
  passes, and the run that completes the set is the PASS. Run it three times, one state each (the order does not matter):

  | state it finds | step | what the run does |
  |---|---|---|
  | nothing holds the conversation (the app closed) | **R2** | adds one message through core's route, finds it queued under the id the add answered, waits (up to five minutes) for you to open the conversation, then checks it ran once |
  | the app holds it, idle | **R1** | adds one message; the app takes it at once; checks it ran once |
  | the app holds it and a turn of yours is running | **R3** | adds one message, finds it queued, withdraws it with core's `delete_queue`, checks it is gone and never runs (300 s) |

  Every run begins with **R5** (the engine's own schema lists `thread/queue/add` with `threadId`, `input` and
  `clientUserMessageId`, and `thread/queue/delete`) and **R4** (one add to a well-formed id no conversation has, to see
  the refusal's number). R4 decides only design 1.3's error row (`error_row_holds`) and never the verdict. Before R2's
  and R3's step comes **R4b** (two adds to the throwaway itself, the second repeating the first's client id, to see
  whether an add Codex refuses on a real conversation leaves a row queued); it withdraws everything it added with core's
  `delete_queue` within a few seconds, decides only `r4b_error_row_holds`, and is skipped in R1 (a holding, idle app
  would take its message at once). No message of the probe's is ever left queued where a step ends early: it is
  withdrawn first.

- **App:**
  - **R2** - quit the Codex app completely first (`watch_thread.py` shows `holders=0` for the throwaway). Run the probe.
    **Wait one minute (R4b adds and withdraws its own two messages first), then, within the next four, open the
    throwaway conversation in the Codex app** (its link) and watch.
  - **R1** - open the throwaway conversation in the Codex app and leave it open and idle (a finished turn on screen,
    nothing running). Run the probe and watch: the message appears at once and runs.
  - **R3** - in the open throwaway, start a long turn of your own (one that runs three to four minutes: ask it to count
    slowly to a hundred, a line each); when it shows as running, run the probe at once. Watch: the probe's message must
    **never** run, not while your turn runs and not after it ends.

- **See:** for R1 and R2: the message ran **once**, as your own words, in the throwaway only, with its marker line at
  its end, as a turn of its own. For R3: nothing of the probe's ran after your turn ended. The record's fields (all
  booleans, counts, a bucket, and R4's number - never a word of the conversation, an id, a marker or a path):
  - R5: `schema_read`, `add_listed`, `add_params_listed`, `delete_listed`, `form_experimental` (the schema needed
    `--experimental`), `schema_ok`; then `route_taken` (core's backend took the App Server route).
  - R4: `refusal_seen`, `refusal_code` (a whole number), `refused_before_acting`, `refusal_checked`,
    `queued_after_refusal`, `error_row_holds`, and `accepted_for_absent` where an add to nobody's conversation was
    accepted (it is withdrawn again).
  - R4b: `r4b_ran` (false in R1), `r4b_first_accepted`, `r4b_refusal_code` (a whole number), `r4b_refused_by_core`,
    `r4b_duplicate_accepted` (Codex took the repeated client id: no refusal to judge), `r4b_checked`,
    `r4b_queued_after_refusal`, `r4b_error_row_holds`, `r4b_withdrawal_checked`, `r4b_withdrawn`.
  - the step: `ran_step` (1, 2 or 3), `held_before`, `add_accepted`, `queue_id_canonical`, `queue_row_found` (core's
    reader finds our marker under that id), `queued_while_not_held` (R2), `taken`, `taken_seconds` (a bucket),
    `marker_rows` (history rows holding the marker; R1 and R2), `turn_started`, `client_id_on_user_item`; for R3
    `queue_reads` (how many reads found the item, at most three a second apart), `deleted` (core's `delete_queue` said
    so), `queue_row_gone`, `marker_rows_after`, `turn_of_ours`; where a step ended early after its add (or its add was
    refused), `withdrawal_checked` and `withdrawn` (nothing of the probe's left queued).
  - the set: `r1_ok`, `r2_ok`, `r3_ok` (this run's, or carried from the record of the same Codex).

- **Record:** the probe settles its own verdict; **nothing is completed by hand** (`measure-verdict` is not used: re-run
  instead).
  - **PASS** - the run that finds the schema listing the route and R1, R2 and R3 each held. Commit
    `docs/evidence/live/measurement-mqr.json`; nu11e's STANDARDS amendment cites it.
  - **FAIL** (the design's five conditions, each with its own note): a double delivery (`marker_rows` 2 or more); a
    missing marker (the item left the queue and no history row holds it, or the queued item has no marker); a queue id
    that is not the row's (`queue_row_found` false while another queued row of ours exists, or in R2 no row at all); a
    delete not confirmed while the item is still queued, or confirmed while it is still queued, or an item that ran
    after its delete was confirmed (R4b's own messages included: `r4b_withdrawn` false while one is still queued);
    the schema not listing the add, its parameters or the delete. Tell the maintainer; `SECOND_ROUTE` stays off.
  - **blocked** - nothing is concluded; the note says what to do and which steps are still to run ("still to run: R1
    and R3"): an add not accepted (check the conversation is a real one), an item not taken in time, who holds the
    conversation could not be read, the queue or the schema could not be read, core's backend did not take the route.
    Fix the state and run again; the earlier steps' passes are carried, on the same Codex. Where the note says the
    message "could not be seen withdrawn", first remove the probe's message from the throwaway's queue in the Codex app.
  - **R6** (an add while a TUI or IDE server holds the thread, M5's setup) is **not measured** here: it needs the Codex IDE
    extension, and nothing records it.

---

## Hand-off checklist for the measurement session

1. **Id.** The measurement id is `mqr` (add it to car-measure's `bridge.ps1` `$script:CarIds`, the main session's file).
   It takes one throwaway conversation (a single uuid), not a list.
2. **The yes.** The probe's yes switch is the bridge's `may_spend`, given as the maintainer's yes (the bridge's
   `-MaySpend -OwnerSaidYes` for `mqr`, which the main session allows beside `mr`); for `mqr` it means the throwaway's
   small turns, never a credit.
3. **Steps.** Three runs, one per state: app closed (R2), app holding it idle (R1), app holding it with a long turn of
   yours running (R3). The third is the PASS. R5 and R4 ride along with each; R6 is not measured.
4. **Guards.** Scratch home for the bridge process; the throwaway conversation only; the checkout's evidence folder; the
   engine is the one in force; the beta.3 candidate's `SECOND_ROUTE` stays OFF (the probe forces its own backend and
   changes nothing the product does). The probe never starts `codex queue`; its helper is core's own App Server child.
5. **Time.** About 15 minutes of waiting in all: R2 up to five minutes for you to open the conversation, then a two-minute
   settle; R1 about two minutes; R3 about five.
6. **Never.** No reset credit (that is `mr`); no password or sign-in; nothing typed into a terminal or an IDE; no
   completion by hand; no real conversation; no second measurement on the same throwaway while one runs; no run on the
   real home without the maintainer's yes; the record is never edited.
7. **After.** Commit `docs/evidence/live/measurement-mqr.json` on the measure branch; tell the maintainer the verdict in
   Korean. A FAIL or a blocked that will not clear goes to the maintainer, with the note.
