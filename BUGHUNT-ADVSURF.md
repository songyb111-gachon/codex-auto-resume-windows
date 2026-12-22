# Advanced surfaces correctness review

## Findings

From `advanced/rust` in PowerShell, set `$env:CARGO_NET_OFFLINE="true"` and run
`cargo test -j 2 -p car-adv --test bughunt_advs -- --ignored --test-threads=1`.
To select one case, insert its name between `bughunt_advs` and `--`.
Tests live in `crates/car-adv/tests/bughunt_advs.rs`. Rust source locations below are relative to
`advanced/rust/crates/car-adv/src` unless stated otherwise.

All 19 tests failed at the indicated checks when run explicitly. Omitting `--ignored` gave 19 ignored
and zero failures. The regular run executes none of the reproductions.

### ADVS-1 · cosmetic · Long mail headers differ on the wire

`courier/channels/mime.rs:226–238` emits a single 80-byte To line for a valid 64-character local part at example.org.
`long_recipient_folds_like_email_message` checks the CRLF and continuation space after To. The recipient is unchanged.
v0.6.26 `courier/channels.py:156–160,172` uses EmailMessage and send_message. Local CPython 3.13.15
BytesGenerator folded this exact header after the colon.

### ADVS-2 · a person sees it · A failed webhook change sends the old bearer token to the new destination

`control/courier.rs:186–202,237` writes the address first. If the second credential write fails, the card reports
failure but `courier/channels.rs:219–236` combines the saved new address with the previous service's bearer token.
`failed_replacement_never_sends_old_token_to_new_url` saves one pair successfully, refuses only the replacement
token write and detects the mixed pair at the HTTP opener during normal drain. Both destinations are fixtures.
v0.6.26 `control/courier.py:115–119` and `courier/channels.py:87–101` have the same sequence.

### ADVS-3 · a person sees it · A backlog exceeds the promised hourly send limit

`courier/outbox.rs:92–114,133–148` limits arrivals. `courier/channels.rs:413–464` sends all due rows.
`delayed_drain_observes_the_hourly_send_limit` fills the queue's hourly allowance, confirms one more is refused,
reopens the store and adds one 3,601 seconds later. All 31 succeeded in one pass at one simulated time.
This exceeds [Editions](docs/EDITIONS.md#todays-capabilities) lines 690–691 and 716.
v0.6.26 `courier/outbox.py:9–11,58–59` explicitly counts notices raised and `courier/channels.py:226–253` also drains them all.

### ADVS-4 · a person sees it · Pairing accepts a code sent after expiry

`courier/channels.rs:568–577,592–629` checks the deadline before the poll. A delayed reply with a message dated
one second past expiry still paired chat 42 and returned success. `code_sent_after_expiry_does_not_pair` starts
the poll one second before expiry. The card gives an explicit expiry at `control/courier.rs:280`.
v0.6.26 `courier/channels.py:309–335` also skips the expiry check after reading.

### ADVS-5 · a person sees it · A replacement Telegram bot inherits the first bot's position

`control/courier.rs:207–211` replaces the bot credentials. `courier/keep.rs:154–160` leaves update_offset intact
on conflict. `courier/channels.rs:569–577` therefore asks the new bot for updates from 981 after pairing the
old bot at 980. `new_bot_does_not_skip_updates_before_the_previous_bots_offset` offers the new bot's code
at 70 only to reads that include it. The second pairing expired with exit 9. v0.6.26
`control/courier.py:123–125`, `courier/keep.py:95–104` and `courier/channels.py:310–315` carry the same offset.

### ADVS-6 · a person sees it · An outstanding poll still pairs with a replaced code

`control/courier.rs:268–280` issues a new code while the old request is open. `courier/channels.rs:558–568,619–629`
compares the response to the original digest. `replacing_a_code_invalidates_an_outstanding_pair_request` received
the new code from the card, then returned the old code from the pending poll. The old request paired chat 42
and reported success. The launch seam reports a start without running another process.
v0.6.26 `courier/channels.py:304–334` also holds the original row throughout the poll.

### ADVS-7 · a person sees it · Forgetting a chat leaves an outstanding command live

`courier/telegram.rs:295–308,327–329,367–390` captures the chat before a long poll and checks the stop flag
afterwards. `control/courier.rs:285–295` deletes credentials without stopping the poll.
`forget_during_poll_stops_the_former_chat_from_pausing` confirms Forget succeeded and the chat is no longer
saved before handing back /pause. The former chat paused the stand-in layer. The capability stayed armed.
v0.6.26 `courier/telegram.py:168–182,199–213` and `control/courier.py:155–165` share this behavior.

### ADVS-8 · a person sees it · Telegram accepts cancellation beyond the displayed list

`courier/telegram.rs:631–648` keeps the full snapshot but displays 20 rows. `control/remote.rs:241–251,271–274`
resolves against all rows. `cancel_only_a_task_the_chat_was_shown` checks the actual outgoing list ends at
task 20, then the stand-in receives a cancellation and the chat gets “task 21 is cancelled.”
[Editions](docs/EDITIONS.md#control-recovery-from-telegram) says cancellation is against the list last sent.
v0.6.26 `courier/telegram.py:297–302,315–326` and `control/remote.py:142–164` do the same.

### ADVS-9 · latent · The resident checks addressed commands against the previous bot's name

`courier/telegram.rs:413–461` caches one name per poller. `changing_bots_refreshes_the_name_used_for_addressed_commands`
checks the command filter, saves a different bot and finds that a command explicitly addressed to the first
bot still passes the filter with the second token. This needs a surviving poller and delivery of the addressed
message. The test does not assert that a live service routes it. v0.6.26 `courier/telegram.py:225–243` also caches once.

### ADVS-10 · a person sees it · Seven local days include eight dates after the spring clock change

`control/analytics.rs:67–71,298–300` and `control/analytics/csv.rs:45–47` subtract fixed seconds for calendar days.
`seven_local_days_across_spring_forward` models UTC−5 changing to UTC−4 on March 8. At 00:30 on March 9,
2026, the lower bound was March 2 instead of March 3. The inclusive query at `state/analytics.rs:197`
can include another day's tokens in both totals and CSV (docs/EDITIONS.md:1521).
v0.6.26 `control/analytics.py:84–86` uses the same arithmetic.

### ADVS-11 · latent · A damaged watch-log timestamp overflows during display

`watchlog.rs:51,97,151–160` multiplies the minute count by 60 in i64. `damaged_journal_time_rounds_like_python`
passes a finite 1e20 to the rounding helper. The debug build panicked on multiplication.
v0.6.26 `watchlog.py:70–74` gives 100000000000000005120 using Python integers, checked locally.
No release build or damaged file was needed for this helper test.

### ADVS-12 · a person sees it · The remote card can name a different chat from the one it obeys

`courier/channels.rs:619–628` replaces the chat ID. `courier/keep.rs:126–135` leaves the old name when the
new chat has neither title nor username. `control/remote.rs:585–588` returns that saved name on the card.
`pairing_an_unnamed_chat_does_not_keep_the_previous_title` pairs a named group then an unnamed chat with
the same bot. The stored ID changed to 43 and the name remained Example Group.
v0.6.26 `courier/channels.py:331–334` and `courier/keep.py:78–88` have the same behavior.

### ADVS-13 · a person sees it · Re-pairing transfers the previous chat's list to the next chat

`courier/telegram.rs:295–302,388–395,584–592` rereads credentials but keeps the last successful list on the
poller without the identity of the chat that received it. `a_different_paired_chat_needs_its_own_list_before_cancel`
sends /list from chat 42, pairs 43 through the code flow and sends /cancel task 1 from 43 without a list.
The stand-in received the cancellation. The list itself did not change.
v0.6.26 `courier/telegram.py:114–115,168–172,211–218,297–302` shares the lifetime.

### ADVS-14 · a person sees it · A webhook gets a second POST after returning success

`courier/http.rs:278–306` reads and discards the body, treating a body timeout after HTTP 200 as a failed
POST. `courier/channels.rs:427–436` schedules it again. `a_success_status_followed_by_a_cut_body_does_not_duplicate_a_post`
counts two POSTs for one notice across a store reopen. The first service call accepted the request and
timed out only on the response body. Both passes use a notice already 60 seconds old, past the second
attempt threshold. v0.6.26 `courier/http.py:250–265` and `courier/channels.py:237–241` also retry.
The documented three attempts permit retries. This case specifically duplicates a confirmed success.

### ADVS-15 · latent · A failed settlement lets a notice exceed three tries

`courier/channels.rs:413–421,460` sends before `courier/outbox.rs:174–193` persists the attempt.
`failed_outbox_writes_cannot_send_a_fourth_copy` uses a scratch SQLite trigger to refuse updates of tries
while reads still work. The stand-in accepted four copies over four passes with the connection closed
between passes. The advertised three tries (docs/EDITIONS.md:716–717) depend on settlement succeeding.
The trigger models a failed write. No real disk was filled. v0.6.26 `courier/channels.py:233,250` and
`courier/outbox.py:83–105` have the same order.

### ADVS-16 · a person sees it · A pairing process that never starts still suspends commands

`control/courier.rs:268–275` writes the pairing before starting the process. On launch failure the card
refuses the operation, but `courier/telegram.rs:268–272,295–301` still sees a live pairing.
`failed_pair_launch_keeps_existing_remote_commands_working` starts with an existing chat. Its next poll
returned a 30-second idle delay without picking up /pause. The marker lasts 120 seconds unless replaced.
v0.6.26 `control/courier.py:142–152` and `courier/telegram.py:168–170` do the same.

### ADVS-17 · latent · A failed list reply can authorize cancellation

`courier/telegram.rs:643–659` sets offered before formatting times. A damaged next check (1e20 seconds)
makes formatting fail. Lines 544–546 return a refusal, then lines 388–395 promote the snapshot after
sending that refusal. `refused_list_does_not_authorize_a_cancel` verifies the outgoing refusal and finds
that /cancel task 1 then cancels the stand-in record with no successful list. v0.6.26
`courier/telegram.py:211–218,294–295,315–326` shares this sequence.

### ADVS-18 · a person sees it · Refusals just after UTC midnight miss the cutoff

`courier/channels.rs:388–389,433–446` checks refusals for the day the pass began.
`state/journal.rs:301–315` counts each refusal using the current clock. In
`refusals_crossing_midnight_trip_the_channel_on_the_twentieth` the pass starts one second before UTC
midnight and the first response arrives one second after. All 21 HTTP 403s reached the service and
were counted in the new day, past the cutoff of 20 at `courier/outbox.rs:23,267–287`.
v0.6.26 `courier/channels.py:216,239–245`, `state/journal.py:158–171` and
`courier/outbox.py:134–142` also use different samples of the clock.

### ADVS-19 · a person sees it · Turning off push notices does not stop the rest of a batch

`courier/main.rs:289–295,325–326` checks arming before the pass. `courier/channels.rs:413–421` rereads
each channel option but never checks that push notices are still armed.
`turning_push_off_stops_subsequent_posts_in_the_same_pass` queues two notices and disarms the capability
in the scratch store during the first POST. The runtime confirms Off before that response returns.
A second POST still started. v0.6.26 `courier/__main__.py:9–10,117–130` and
`courier/channels.py:226–233` also check the capability once per pass.

## Suspected

- `courier/channels/smtp.rs:636–660` resolves names synchronously and gives each candidate address a full
  connect timeout. The shared deadline is applied to subsequent stream operations. I did not emulate a slow
  resolver or a set of unresponsive addresses. No real DNS or mail service was used.
- `report/github.rs:299–318` starts a timeout but writes stdin synchronously before checking it. A child
  that will not read a large report might keep the caller waiting. No CLI child or publication was run.
- `report/flow.rs:401–409,562–563` caps builds at four but retains checked write lists by digest.
  I did not run enough distinct successful checks in a single bridge to measure growth.
- `control/analytics/csv.rs:199–209` truncates an existing export before writing a replacement.
  A short write followed by an error could leave a partial file. I did not simulate disk exhaustion.

## Coverage and limits

Review order by frequency and consequence for users who enable these features

1. Watcher notices, saved destinations, queue limits, retries and delivery over HTTP and SMTP.
2. Telegram pairing, status page and remote decisions that can affect a waiting recovery.
3. Bridge and window requests, session and chat views, local times and displayed evidence.
4. Less frequent report preparation, publication decisions, compatibility and self-check results.

Read the CORE, CONTROL and INSTALL finding lists and limits first. Excluded their findings including CTL-04.

Traced notice selection in `engine/push.rs`, the card's credential operations, queue timing, channel dispatch,
SMTP and HTTP response handling, Telegram pairing, command selection, list snapshots and cancellation into
the layer. Read the status routes, page fetches, feed parsing and resident lifetime. Sampled address and
international name handling, chat and queued image storage, analytics and CSV, watch-log rounding, and
the report build, save, check and send paths. Compared the scoped changes since `8afc5b77d`, including
the new session rows and recovery session selection. No reproduced finding here is attributed to that refactor.

The v0.6.26 comparisons are by tag source except for the two Python operations noted above. Test doubles
provide credentials, HTTP replies, remote actions and clocks. The SQLite stores use new temporary homes.
Reopening means closing and reopening the store, without a process crash. No real user state, GUI, watcher,
GitHub calls, Codex sessions or network connections were used. The tests exercise Rust entry points directly.

I did not exhaustively review every control command, compatibility view, evidence or measurement display,
auto-check, report schema or standard bridge handoff. I did not run a real TLS exchange, test the full
language, IDNA or long-path matrix, render the page, reproduce a sleep or clock rollback, run a soak,
or run the full differential and CI suites.
