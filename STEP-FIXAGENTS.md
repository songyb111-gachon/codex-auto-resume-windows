# #83 · Queued continuations in the VS Code Agents window

The seven findings reproduce by tracing base `21e66f5bd`. The locations below
refer to that base. The rule for a miss is in the header of
`advanced/rust/crates/car-adv/src/state/agent_host.rs`.

## Findings and checks

1. `runtime/agent_host.rs:81–96` let every Queue for opening answer pass.
   P16 now checks the same wait for a free conversation and for a queued
   one under review. A receipt identifies a conversation even if it began
   in the extension. Tested by `agent_host_moved_across_each_restart_boundary`.
2. `state/agent_host.rs:43–58` erased the first SDK's miss at selection,
   before the cooldown at `dispatch.rs:333`. The original option is still
   read. Additional versions have independent entries. Only switching the
   feature off resets them. Tested by
   `a_host_miss_survives_restart_but_only_blocks_that_sdk_until_reset`.
3. `routes.rs:73–76` discarded the owner after the preflight check.
   `dispatch.rs` now binds the claim before the queue call. A fingerprint
   of the Agents PID, creation time and SDK survives restart in a private
   member of the existing gate JSON. The next claim replaces the vector.
   Readers that know only the original gates ignore that member. The watch
   takes back a replaced owner's message and still checks history before
   any release. See `AgentWindowDiff.test_queue_owner` for replacement,
   PID reuse, SDK change, Desktop takeover and unchanged owners.
4. Without Desktop, `freshness.rs:258–263` returned unknown and
   `tosession.rs:61–73` eventually called that a session timeout.
   The watch checks the writer independently. A free lock ends the session.
   An unverifiable owner at timeout gets a final take-back without a
   capability trip or release for another send. See the both-closed and
   unknown cases in the same diff.
5. `watch.rs:540–558,271–273` could lose the notification between the
   withdrawal commit and settlement. A confirmed timeout can now restore
   its SDK wait from that row before release. A newer activation ignores
   an earlier submission. The restart table covers both sides of the send,
   the miss write and settlement, checking the queue and send count.
6. `runtime/agent_host.rs:90–100` attributed the next attempt to a holder
   selected earlier. Selection no longer writes a stamp. A fresh session
   selection discards any obsolete preview entry. Tested by
   `agent_host_selection_cannot_own_a_later_extension_timeout`.
15. `surfaces/session_rows.rs:37–49` treated a queued state or an old error
    as proof of an open window. Pending now verifies the sole live writer,
    creation time and SDK path. Tested by
    `agent_host_held_requires_a_current_sole_writer`. No window text changed.

## Changelog

* After a missed delivery, Queue for opening also waits for the affected Agents conversation (#83).
* An Agents delivery timeout now pauses only the affected SDK version, even across watcher restarts (#83).
* When another window takes over a conversation, the watcher withdraws the previous window's queued message (#83).
* Closing Desktop and Agents together or losing sight of the writer no longer counts as an Agents delivery failure (#83).
* A cancelled attempt in Agents no longer makes a later VS Code extension timeout look like an Agents failure (#83).
* Pending now says an Agents window is open only when it holds the conversation (#83).

* Agents 창이 메시지를 받지 못하면 해당 대화는 ‘열 때 대기열에 추가’ 기능에서도 대기합니다(#83).
* Agents 창의 메시지 수신 시간이 지나면 해당 SDK 버전만 대기하며, 감시자를 다시 시작해도 대기가 유지됩니다(#83).
* 다른 창이 대화를 넘겨받으면 감시자가 이전 창에 보낸 메시지를 대기열에서 회수합니다(#83).
* Desktop과 Agents 창을 함께 닫거나 대화를 연 프로세스를 확인할 수 없을 때는 Agents 전송 실패로 처리하지 않습니다(#83).
* Agents 창에서 전송 시도가 취소된 뒤 VS Code 확장 프로그램에서 수신 시간이 지나도 Agents 창의 실패로 기록하지 않습니다(#83).
* 대기 목록은 Agents 창이 실제로 대화를 열고 있을 때만 열려 있다고 표시합니다(#83).

## Verification

* `car-engine` and `car-scheduler` passed all 22 tests, including the
  standard edition's NULL plug and claim checks. The selected `car-adv`
  library and `goaltry_world` cases passed all seven tests, including
  `agent_host_unconfirmed_delete_neither_releases_nor_pauses`.
* `python -X utf8 rust/tools/check_groundwork.py` passed. All 31 advanced
  Python tests in `test_advanced_agent_thread_trigger`,
  `test_advanced_chat_paused_queue`, `test_advanced_prompt_queue`,
  `test_advanced_queue_for_open` and `test_advanced_queue_held` passed.
* Both workspaces passed `cargo fmt --all --check` and Clippy with warnings
  denied for the touched crates (standard all targets, advanced library
  and `goaltry_world`). `run.py --reference v0.6.26 --reference-python system
  -k diffs_agent_window` passed on Python 3.13.15. The six differences
  matched the entry, with zero unclassified or stale cases. Each of the
  eight scenarios sent and deleted exactly once.

## Verification limits

No live Agents, Desktop, screenshots, full lanes, soak, publish or install.
Whether live Agents consumes the queue remains unmeasured. No GUI edit or
new picture is required. `tests/rustdiff/LEDGER` excludes behavioral
differences. The judged cases belong in `tests/rustdiff/intended.json`
under the existing #83 decision.
