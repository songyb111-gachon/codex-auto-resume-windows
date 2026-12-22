# VS Code Agents window (#83)

The 2026-12-22 decision applies to the advanced edition. P19 excludes
`vscode_agent_host` even when the app and the new client both write
`vscode`. P18 keeps the existing VS Code selector on the plug boundary.
The reader and Pending distinguish `agent_host` from `ide`. An unknown
originator still follows the existing widening rule.

The host executable must be under the current roaming profile's Code or
Code - Insiders Codex SDK cache, as written or resolved. The SDK version
comes from the running holder's cache path. It is checked again with the
PID and creation time. A session delivery uses the existing claim, marker,
queue, timeout and take-back. Internal stamps in the existing advanced
options table isolate a missed handoff across watcher restarts. Turning
the option off clears them. Without a readable version, use the off/on
reset. No permission or Codex configuration is written.

The background routes check the rollout's originator and the profile its
last turn was saved with, read from the end of the file and kept while its
size and time stand. The server session checks again before it sends a
resume request, including model restoration. A file that cannot be read, a
line too long to read (a picture) or a last line cut off keeps no
conversation back: 36 of 104 conversation files of one PC hold such a line. A VS Code-only profile can belong to a conversation started
elsewhere. For a new conversation, start in the extension or the Codex app.

## Live measurement still required

UNMEASURED. The source and stand-ins cannot establish that a live Agent
Host drains the queue. MO and M5 for other clients do not establish it.

1. Use a disposable Windows profile, test account, isolated Codex home and
   empty project. Record the VS Code channel and build, the SDK cache
   version and the configured Codex version. Repeat for stable and Insiders.
2. In VS Code open the Agents window, choose the local Codex agent and
   start a fresh chat. Ask for a harmless task that can be interrupted by
   a controlled test usage limit. Leave the window open and the Codex
   desktop app running. Keep the chat closed in Desktop.
3. Read the matching threads row's source and the rollout's session_meta
   source, originator and cli_version. Check the latest turn_context for
   the saved permission profile. Verify the sole writer lock holder's
   executable under agent-host/sdk-cache/codex, PID and creation time.
   Retain only categorical results and versions, no paths, ids or content.
4. Check that the desktop widening option alone leaves this chat alone.
   Enable recovery for other sessions, acknowledge the warning, and
   reproduce an eligible interruption. Let the reset pass without typing.
   Read Pending, the claim, thread_available gate, marker and queue entry.
   At dispatch check the same lock holder. Look for exactly one new turn
   with that marker in this chat, its completion and queue removal.
5. In a second trial keep the holder idle through the delivery window.
   If it does not take the message, verify withdrawal, the Agents-only
   wait and no duplicate after another tick and watcher restart. Verify
   a fresh terminal chat and extension chat can still recover. Test off/on
   and an SDK update separately. Repeat with the holder closed before
   delivery, and with a different holder before dispatch.
6. Close both clients and enable background recovery in the test profile.
   Check an Agent Host chat and a chat started elsewhere then resumed
   in Agents with a vscode-workspace profile. Neither should get a server
   resume or a turn. Compare the saved permissions before and after.
   Record any case that could not be induced as unmeasured.

## Changelog candidates

* Recover every Codex app conversation now leaves VS Code Agents chats alone (#83).
* Recovery for terminal and VS Code conversations now includes the Agents window, where delivery has yet to be verified (#83).

* Codex 앱의 모든 대화를 복구하는 옵션이 이제 VS Code Agents 창의 대화를 건드리지 않습니다(#83).
* 터미널과 VS Code 대화 복구 옵션에 Agents 창이 추가됐으며, 이 창에서 메시지가 실제로 전달되는지는 아직 확인하지 못했습니다(#83).
