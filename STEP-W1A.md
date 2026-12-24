# W1a · Text fields for the Rust windows

## First checks after the review

1. With a Korean IME on, move from a composing field to Password, then back. No password preedit, candidates or readable value may appear. The old field receives at most one commit. Repeat with Esc, a click, Tab, a draft switch and the same syllable typed twice. A cancel must leave the original selection intact.
2. Reconvert the finished word in `😀 한국`. Only 한국 changes. While the candidate list is open, replace the draft. The old confirmation must fail. Compare Microsoft IME and compatibility mode. Check delayed END and result messages during a page update.
3. With Narrator, compare Value, DocumentRange, selected text and bounds while composing. Retain a range across an emoji replacement. Speech must use whole characters. Scroll to both ends of a narrow single line. Only visible characters should be reported.
4. In Hebrew with `ABC 123`, move in both directions across each boundary. The caret must move in the arrow direction. Double-click the last half of a letter, then drag past the viewport. Selection must wait for scroll ticks. Test zero lines, one line and one page per notch.

## Review of 2fd484e6f

The following paths are relative to car-ui/src/edit and car-platform/src/ui. The first two findings are risks established by inspection. Neither was observed on a live desktop. The other cases have failing pre-change tests in this worktree.

| Finding | Evidence and regression coverage |
|---|---|
| 1 | ime.rs:182–202 passed inactive password messages to default processing. The password target now detaches the context. Check restoration with the hidden-window test below. |
| 2 | ime.rs:182–206 synchronously called the page before window.rs:114–135 could defer delivery. `field_mailboxes_outlive_a_page_borrow_and_keep_their_order` holds a mutable page borrow through a sequence of posts. |
| 3–4 | `completion_cannot_write_into_a_reloaded_draft`, `retired_owners_cannot_change_a_new_start`, and `a_cancel_cannot_turn_into_text_on_blur` cover ownership and zero flags. |
| 5 | `confirm_requires_the_original_feed` and `the_returned_buffer_must_be_the_one_offered` check changed drafts, malformed records, replay and supplementary characters. |
| 6, 9, 10, 15 | tests/review.rs exercises typing before End, the trailing half of a word, visual motion in Latin and digit runs, dragging outside and the caller's wheel policy. |
| 7, 11, 12 | tests/review.rs checks preedit and horizontal reveal. access/text/tests.rs checks visible clipping and a retained range after a surrogate or combining sequence replaces its text. |
| 8 | tests/review.rs covers a step back to the committed value and overflow of signed integers. |
| 13 | In model.rs one delete previously retained 1,000,000 bytes. A hundred one-byte deletions now retain 100 text bytes, excluding metadata. layout.rs counts bytes submitted for shaping. End typing and undo in a million-letter wrapped draft each submit at most 8,192 bytes in the test. |
| 14 | tests/review.rs checks split CRLF, a combining mark at a selected end and tail following. See gui/InstallerWindow.cs:1389,1481,1561 for AppendText. |

## IMM and layout details

The [Microsoft RECONVERTSTRING member descriptions](https://learn.microsoft.com/en-us/windows/win32/api/imm/ns-imm-reconvertstring) are the reference for the Unicode record. The local SDK imm.h gives the eight DWORDs in order. The live documentation could not be checked in the offline worktree.

| Member | Unit and origin used by the Unicode handler |
|---|---|
| dwSize, dwStrOffset | Bytes for the allocation and bytes from the start of RECONVERTSTRING to the buffer. The header occupies 32 bytes. |
| dwStrLen, dwCompStrLen, dwTargetStrLen | UTF-16 code units without the terminator. The example contains five, with two in the word. |
| dwCompStrOffset, dwTargetStrOffset | Byte offsets from the string buffer. The emoji and space occupy three WCHARs, so both offsets are six for 한국. |

A queue belongs to one editor. A new start gets a generation. Before calling IMM the hook captures the owner so reentrant completion cannot finish a newer generation. A physical key can arm a fresh result without START. Windows supplies no generation number for unsolicited messages. Check the order of delayed notifications on the live IME. Confirmation checks the returned buffer against the offered text, validates cluster boundaries and consumes the offer. A pending asynchronous change prevents a synchronous request from returning stale text.

The visible preedit is also the accessible document. During composition UIA write and selection requests are refused to preserve the replacement target. Retained ranges expand to character boundaries and maximum lengths round down. Long wrapped drafts reuse complete DirectWrite rows with their lookahead. Ctrl+Up/Down and triple-click still use hard breaks. An edit that changes subsequent wrapping may require reshaping subsequent rows. The measured bound applies to the end-edit fixture. Logs follow the tail with a collapsed selection while already at the bottom. A reader's selection or earlier viewport is preserved.

## Connections

- The page chooses a `car_ui::edit::Maker`. `drawn(Field::new(kind, name))` builds a `TextField`, also a `Widget`. The native fallback would supply its own maker and keep the outer well. There is no native maker in this step. Use `Editor::new` for a typed tree node or `TextField::editor` for the drawn implementation.
- W2 and W3 supply the localized name and optional placeholder. Set `Field::limit` for a MaxLength override. `load` replaces a saved value and clears history. `append` adds to a log. Give `Counter::custom` the committed value and use Danger when `over()` is true. The 2,000 count is a warning, independent of the default 32,767 UTF-16 input budget including CRLF. `Drafts::put/switch/stored` keep one box for all reasons. Use the existing preview and Save validation for placeholder names and localized refusals. Clear with `load("")` and return focus.
- W1b routes the spin buttons, Up/Down, Enter and blur to `Number::handle`. Apply its returned `Set` with `set`. Route typing and pointer input within `Number::room` to `Number::editor`. The existing control owns the outer ring.
- The window paints after layout and before hit testing. `arrange` takes the inner room in client DIPs for a separate pass. Route window events to `route` with `Clicks` from the system double-click settings and `clipboard::System(window.number())`. Set `Clicks::wheel` to `Wheel::Lines(n)` or `Wheel::Page` from the system wheel settings. Pass unhandled events to the page. Capture during a press, send Beat while dragging outside, release on Up or Uncaptured. Mark the node dirty on input. Call `blink` on the window's caret timer. For a held track use `bar(Bar::Held)` with the pointer and clock at the usual repeat rate.
- W1c opens one menu per request. For `Reply::Menu` use `menu_at` with the pointer in client DIPs or None at the caret. Use `menu(clipboard.available())`, including mnemonic, rule, shortcut and enabled state. Send its action to `run`. Deduplicate WM_CONTEXTMENU if handling the key directly.
- Keep the session returned by `car_platform::ui::ime::attach(&window)`. Call `session.focus(editor.ime_target())` on every field change, **including passwords**, and `session.focus(Target::None)` on leaving fields. Drain the old field with `receive()` before switching drafts or dropping it. On Woken, drain all outstanding editor mailboxes and invalidate changed nodes. The input router also drains before dispatch. Call `session.complete()` and drain before moving the caret by program. After arranging or scrolling, call `ime::place` with the caret and display scale.
- W0e uses `access::read` inside the existing Access callbacks after layout. The provider requests word and character runs lazily on the window thread. Unchanged paragraphs keep their run data. `access::perform` resolves the key. Forward Write, SelectText and ShowText to `Editor::perform`. Redraw before the next access update. Text and selection events go to listening clients. Password values never enter this document.

## Differences and remaining checks

The editor uses Windows ICU boundaries and DirectWrite. Clusters stay whole at a paste limit. Punctuation, navigation across mixed scripts, wrapping and undo groups can differ from EDIT. Offsets count UTF-16 with LF internally. Clipboard text uses CRLF. Runs split before 255 bytes where possible at a word, then a cluster, then a scalar for a single oversized cluster. This last split creates no caret stop. Numbers accept signed decimal integers. UIA exposes plain text with a single selection. Unsupported formatting attributes use UIA's reserved value. Magnifier gets selection events. There is no TSF store or custom touch handle. The editor is a library, with no shipping window, C# changes or live comparison here.

The main session runs `ui::ime::tests::reconversion_size_and_buffer` and `ui::ime::tests::password_detaches_and_restores_the_shared_context` (ignored, never shown) and the existing window and cross-process access suites under gui_lock. Live checks need a build under outputs and disposable text.

1. Compare C# and Rust at five scales, light, dark and high contrast. Match well, focus, selection, caret, bar and number buttons. Check mirrored Arabic, Hebrew and Persian.
2. Type Korean slowly and fast. Verify syllable transfer, Backspace, Esc, language switch and no duplicate or lost text on click, Tab or app switch.
3. Press Hanja mid-syllable and on a finished word at 100, 150 and 200 percent after wrapping, scrolling and changing monitors. Candidates follow the caret. Conversion replaces only the word.
4. Try emoji panel and dictation. Input lands once at the caret. Round-trip blank lines and emoji through another program. A busy clipboard leaves Cut intact. Password Copy, Cut and Undo reveal nothing.
5. With Narrator, check label, role, value, character, word, line, edit echo and reversed selection. Magnifier follows the caret. In Accessibility Insights check Value, DocumentRange, Select and offscreen bounds. Password has no readable text.
6. Measure live swap-chain keystroke p99 on an idle machine. Target below 16.7 ms. Decide on TSF or a native child only after the live checks.

Local scope excluded render_jobs (picture files), tests/access.rs and ui::access::tests (GUI lock), the ignored controls matrix and recordings, non-UI platform tests and live interaction. Tests used in-memory drawing, a stand-in clipboard, synthetic composition and direct COM calls. No live timing or pixel parity claim.
