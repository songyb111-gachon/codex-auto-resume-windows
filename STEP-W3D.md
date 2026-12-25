# W3d, second pass — recorded Advanced window

## Host and scope

* Run `cargo build --locked -j 2 -p car-adv-window --example advanced_job` in `src/advanced/rust`. The example accepts the same environment job as `dashboard_job` and refuses arguments. It paints offscreen from Answers. No live bridge process, HWND or screenshot is needed. It is an example target in the advanced workspace only. No changes to builds, editions, packaging, dependencies, budgets or locks.
* Both examples compile `src/rust/crates/car-window/examples/dashboard_job/driver.rs` and `canned.rs` by relative path. The common host, test fixture reader and canned transport stay outside the product. No dependency feature or second implementation is needed. Each new form gets its own plug, with the edition words resolved before the tab is measured. The default factory in the standard example supplies NoPlug. The 18 Korean soft light standard PNGs matched the pre-extraction PNGs byte for byte. Both runs reported the same missing timeline answer.
* In car-window, header.rs uses the existing tab_text and a default-false split_page in plug.rs. A split page owns its top gutter and trailing scrollbar. Standard scrolling pages retain the original insets. The example forwards the snapshot and respects page-owned scrolling after render. It remounts settled extension cards when requested. No new polling, thread or repeat.
* AdvancedPage.cs and AdvancedRender.cs map to frame, model, render and the new example. The bridge takes the language preference (including `system`). The resolved locale still controls clocks, text and direction. The page places the list, detail card edges, state labels and values, first field heading, warnings, check lines, logs buttons and command gap using the original margins. Render selection keeps the list at its initial offset. Live input still reveals the selected row. Frame 0 has no capability argument. C# selects the first row, so it has the same content as frame 4.
* AdvancedAnchor.cs includes the Power Tasks log query from SettingsPower.cs. AdvancedKeepOn.cs keeps its accent notice margins. AdvancedFleet.cs leaves no space for an empty extension. frame.rs clips the list card lift at the shared boundary, where the opaque C# detail panel starts. No changes to reset, editor, message, watch or chat implementations. A job test supplies a feed outage, an early check and a peer, checks the usage note and returns to the Overview and Advanced tabs. The eight jobs have no early_check, feed or fleet_on data. History and Pending still need W3e's list extensions. In particular the Pending picture lacks the four extra rows and scheduling command, which also changes the measured columns.
* The only car-ui addition is `src/list/chips.rs`, wired by list/mod.rs and list/view.rs. A list can opt in to the physical-left inset of a mirrored native subitem. Reading direction is unchanged. Other lists keep the default. Advanced prose uses display-only break hints for Cyrillic, Japanese punctuation, slash commands and hyphenated identifiers. Accessible names retain the input string.
* W3e merge notes — lib.rs adds split_page beside render_state. In frame.cards the head, warning spacing, logs button and first About caption changed. Insert Examples after the requirements line and keep the existing special-card insertion points. Features.more, Features.receive, list_ext and timeline_line are untouched. page.rs also changes construction, build, act, changed and reply. Keep the private reply tag separate from status reads. New page renderers can own scroll positioning via render_state. There is no extra read loop in the host.

## Private clipboard and bridge

AdvancedRemote.cs maps to remote, page and `car-platform/src/ui/clipboard/private.rs` via clipboard.rs. Only a live page installs the private writer. The render state has a non-writing stand-in. The writer requires an active window on its thread and refuses under CAR_NO_REAL_SECRETS. All blocks are prepared before emptying the clipboard. While it is open, three zero DWORDs are transferred in order under ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory and CanUploadToCloudClipboard, followed by terminated Unicode text. A failure stops the transfer and frees unpublished blocks. There is no ordinary clipboard fallback. This requests Windows exclusions. It cannot control arbitrary third-party readers. No real clipboard or token was used.

| Source or event | Bridge commands and arguments, in order |
|---|---|
| Form and page | Shared dashboard job reads, advanced-words with locale preference, advanced-list {}, advanced-statement with capability and preference, then the existing conditional capability reads including advanced-watch-log for non-actions. All eight recordings resolved without missing-answer notes. |
| Overview peers | advanced-fleet {} when fleet_on, resolved from the canned job. Feed and early note use the snapshot. |
| Copy address | advanced-api {"copy":true} with host only for a current selected LAN host. The initial choice is the first listed host. Loopback omits host. |
| Copy token | advanced-api {"copy_token":true}. Both copy calls are actions. Only the internal reply tag changes to api.private. Status reads remain advanced-api {}. Copy fields are discarded from status answers. |
| New token | advanced-api-token-new {}, private copy of a successful copy_url if present, then advanced-api {}. |


## Verification

* `cargo test --locked -j 2 -p car-adv-window` passed 34, and `--example advanced_job` passed 2. The two audit tests cover 15,136 configurations. There are 22 locales, 53 capability names plus a web report and unread state. All ten scale/text pairs per state rotate through the three designs and three appearances, with a common baseline. Another 1,980 visits cover every locale/design/appearance/scale/text combination with rotating states. The 108,900-state Cartesian product was not run.
* `cargo test --locked -j 2 -p car-window` passed 166, with hidden_main_installs_the_provider_and_names_caption_commands ignored. `--example dashboard_job` passed 5. `cargo test --locked -j 2 -p car-ui --lib` passed 190, with hidden_sessions and pop_out_windows_are_separate_and_never_shown ignored. All three require a GUI lock. No windows were opened or captured.
* `cargo test --locked -j 2 -p car-platform --features ui --lib ui::clipboard` passed 2. The mock transfer checks each refusal point and ordering. Remote tests exercise a concurrent status read, refused and duplicate replies, host arguments, unavailable copy and failed private writer. No OS clipboard round trip was attempted.
* In both workspaces `cargo fmt --all -- --check` and `cargo clippy --workspace --locked -j 2 --all-targets -- -D warnings` passed. `check_groundwork.py` passed. The Python standard group (test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and test_repeat_coverage) passed 86 tests. The advanced group (test_advanced_rust_placement and test_advanced_stack) passed 20.

### Measured geometry

Across the 408 Advanced frames, the identical solid runs at x 1417 (detail card interiors), x 550 (list card), x 44 (list dividers) and y 864 (command button interiors) establish the same sampled edges. All 4,488 visible status chip spans also matched, measured across the row center at y 278 + 52 × row relative to the row's own background. These probes use the normalized coordinates below. They do not establish equality of corner anti-aliasing or shadows.

### What still differs

* The right scrollbar thumb remains longer in Rust. It measures the whole stack including content below the viewport. W3e owns AdvancedExamples.cs (the example button after the statement), AdvancedResets.cs (13 and 18), AdvancedQueue.cs (21) and AdvancedWatch.cs (the two shadow capabilities, 14 and 44). Those five frames have the largest differences. No placeholder height was introduced. Recheck the thumb after merging W3e. The stills alone cannot attribute every pixel of the length difference to a particular offscreen control.
* The Arabic C# capture has an additional native-looking scrollbar over the list's outer edge, approximately x 1465–1489 and y 221–819 before normalization. The inner scrollbar and chips remain mirrored. Rust draws just the product's inner scrollbar. The extra strip is not reproduced.
* The largest text differences are Japanese wrapping and glyph spacing, and Arabic mixed-script runs. JA 6 is a clipped line, 7 and 43 wrap one character differently. AR 42 and 52 have a five-pixel span difference. In the other flagged Arabic headings and KD 50 each edge moves one pixel in opposite directions, so the span changes by two. The raw comparisons count all font rasterization, shadow, outline and anti-aliasing differences as unequal. No baseline-by-baseline or every-pixel parity claim.
* These recordings do not show all controls lower in a card. They cannot verify the live clipboard, every scroll position, or the layout of W3e's pending changes. No picture assets were checked in or regenerated for shipping.

### Last change and measurement boundary

After clipping the shadow, the car-adv-window format check, Clippy for all targets with warnings denied, both advanced_job tests and 32 library tests passed again. The two layout audits had passed before clipping and were filtered out of that last rerun. The complete comparison before clipping counted 110,351,900 differing pixels originally and 34,388,936 after the main changes. The final subset includes 270 frames across five full looks plus Korean soft light frame 0. English classic increased by seven differing pixels across 54 frames. The other four complete looks and the Korean sample improved.

The full tests, the geometry probes and the 432 before/after comparisons below preceded the final paint-only adjustment in frame.rs. In a light soft look, the rail shadow extended across the detail boundary (x 564 through approximately 579 at this scale). Rail now delegates to Card with the shadow clipped on the detail side. It forwards the same face, ground and overhang and makes no layout change. The example was rebuilt and the final comparisons completed below. The repeat was stopped during the Korean plain dark look to stay within the time limit. A dash means no final measurement. The earlier full matrix follows so these results can be compared with it. The final paint edit was formatted and built. The earlier full verification was not repeated after it.

| Look | Frames | Before clip | With clip |
| --- | --- | --- | --- |
| ar-soft-light | 54 | 4874061 | 4174698 |
| en-classic-light | 54 | 2882884 | 2882891 |
| en-soft-dark | 54 | 4129282 | 3492841 |
| en-soft-light | 54 | 4717541 | 4070198 |
| ja-soft-light | 54 | 5607196 | 4959853 |
| ko-soft-light | 1 | 82505 | 69809 |

| Frame | ar-soft-light | en-classic-light | en-soft-dark | en-soft-light | ja-soft-light | ko-soft-light |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 77323 | 54654 | 66049 | 75849 | 91650 | 69809 |
| 1 | 49673 | 25284 | 37291 | 54999 | 58968 | - |
| 2 | 106003 | 75049 | 86876 | 106246 | 114145 | - |
| 3 | 47754 | 32329 | 46232 | 51383 | 62169 | - |
| 4 | 77323 | 54654 | 66049 | 75849 | 91650 | - |
| 5 | 76867 | 51556 | 62727 | 73811 | 91326 | - |
| 6 | 79801 | 56197 | 67703 | 77701 | 94942 | - |
| 7 | 77298 | 51753 | 63010 | 74255 | 95002 | - |
| 8 | 82449 | 57434 | 69030 | 78623 | 99415 | - |
| 9 | 77998 | 52612 | 63940 | 75089 | 90459 | - |
| 10 | 77583 | 52990 | 64247 | 75367 | 90755 | - |
| 11 | 77817 | 52739 | 64190 | 75310 | 90455 | - |
| 12 | 76089 | 51759 | 62855 | 74055 | 89017 | - |
| 13 | 78823 | 52902 | 64442 | 75831 | 92262 | - |
| 14 | 80239 | 57546 | 69506 | 79268 | 97592 | - |
| 15 | 77193 | 53038 | 63974 | 75079 | 90433 | - |
| 16 | 72385 | 44175 | 55800 | 67573 | 78013 | - |
| 17 | 76541 | 52193 | 63158 | 74281 | 90333 | - |
| 18 | 78070 | 53427 | 64463 | 75785 | 91925 | - |
| 19 | 75301 | 49358 | 60360 | 71338 | 83287 | - |
| 20 | 76061 | 51798 | 62809 | 74027 | 91074 | - |
| 21 | 77429 | 51940 | 62820 | 74071 | 90710 | - |
| 22 | 76201 | 51071 | 62030 | 73164 | 89090 | - |
| 23 | 76085 | 51733 | 62671 | 73678 | 91082 | - |
| 24 | 75979 | 51474 | 62360 | 73382 | 89113 | - |
| 25 | 80799 | 58580 | 69867 | 78954 | 98008 | - |
| 26 | 81078 | 59002 | 70260 | 79274 | 100157 | - |
| 27 | 78109 | 52216 | 63154 | 74045 | 89163 | - |
| 28 | 76913 | 54259 | 65614 | 75372 | 92530 | - |
| 29 | 77052 | 52731 | 63628 | 74676 | 90593 | - |
| 30 | 77748 | 55951 | 66854 | 76852 | 93042 | - |
| 31 | 75439 | 51609 | 62338 | 73756 | 90048 | - |
| 32 | 76272 | 51664 | 62621 | 73714 | 89584 | - |
| 33 | 76965 | 52250 | 63095 | 74206 | 89129 | - |
| 34 | 77002 | 53180 | 65406 | 74944 | 89307 | - |
| 35 | 76354 | 52740 | 63719 | 74960 | 90939 | - |
| 36 | 77488 | 54621 | 65818 | 75915 | 95129 | - |
| 37 | 80432 | 60224 | 71485 | 80500 | 99423 | - |
| 38 | 78465 | 53593 | 64471 | 75627 | 92625 | - |
| 39 | 77018 | 52650 | 63561 | 74690 | 91575 | - |
| 40 | 78421 | 54566 | 65823 | 75888 | 91973 | - |
| 41 | 76208 | 51731 | 62577 | 73605 | 90401 | - |
| 42 | 78155 | 53259 | 64182 | 75333 | 89433 | - |
| 43 | 80704 | 56494 | 67977 | 77633 | 103325 | - |
| 44 | 83732 | 62148 | 73717 | 82532 | 106725 | - |
| 45 | 76388 | 52006 | 62991 | 74156 | 90016 | - |
| 46 | 77000 | 54854 | 66044 | 76182 | 92411 | - |
| 47 | 76160 | 51661 | 62477 | 73565 | 89310 | - |
| 48 | 76151 | 51906 | 64093 | 73867 | 90058 | - |
| 49 | 78741 | 56659 | 68106 | 77698 | 93399 | - |
| 50 | 82436 | 61859 | 73243 | 82134 | 107033 | - |
| 51 | 83198 | 62262 | 74042 | 82436 | 106553 | - |
| 52 | 79882 | 56049 | 67300 | 77349 | 95059 | - |
| 53 | 76103 | 52502 | 63786 | 74321 | 88038 | - |

## Recorded comparison

The read-only C# reference supplies 54 frames per look at 1500 × 927. Before is the first runnable Advanced job with the original page geometry. There was no Advanced example at the starting revision. After uses the revised page. Each number counts unequal pixels reported by car-ui’s `window_jobs compare`. The comparisons used the recorded answers and fixed clock in fresh output folders, without a live bridge. The following totals cover frames 0 and 4–53 only.

| Key | Recording | Before | After | Reduction | Thumb end Δ px | Detail ink exceptions |
| --- | --- | --- | --- | --- | --- | --- |
| AR | ar-soft-light | 14979770 | 4670631 | 68.82% | +4 to +83 | 8, 12, 13, 23, 24, 35, 42, 52 |
| EC | en-classic-light | 10798363 | 2750229 | 74.53% | +4 to +78 | none |
| ED | en-soft-dark | 13320324 | 3958885 | 70.28% | +4 to +78 | none |
| EL | en-soft-light | 14258197 | 4504913 | 68.40% | +4 to +78 | none |
| JA | ja-soft-light | 14984482 | 5371914 | 64.15% | +4 to +81 | 6, 7, 43 |
| KD | ko-plain-dark | 10523449 | 2642553 | 74.89% | +4 to +77 | 50 |
| KL | ko-soft-light | 14221209 | 4236110 | 70.21% | +4 to +77 | none |
| RU | ru-soft-light | 14820706 | 4737814 | 68.03% | +2 to +70 | none |

### Residuals by region

Each cell gives differing pixels across the 51 frames, pixels with a channel difference over 130, and the maximum absolute channel difference. Coordinates are zero-based, half-open, normalized by reflecting RTL horizontally. The shell and commands include their shadows. The rail includes its inner list and scrollbar. The detail region includes card outlines, shadows and glyphs. The last 25 pixels include the page scroll track. These are counts of real differences, with no threshold applied to the main comparison.

| Look | Shell y < 194 | Rail x < 564 | Detail x 564–1474 | Track x ≥ 1475 | Commands y ≥ 832 |
| --- | --- | --- | --- | --- | --- |
| AR | 766428 / 0 / 107 | 1440264 / 0 / 102 | 2197433 / 1097 / 231 | 49866 / 0 / 44 | 216640 / 0 / 47 |
| EC | 365160 / 0 / 119 | 709345 / 0 / 15 | 1537765 / 12 / 131 | 22560 / 0 / 35 | 115399 / 0 / 13 |
| ED | 538968 / 0 / 109 | 795236 / 0 / 13 | 2352916 / 0 / 120 | 24753 / 0 / 63 | 247012 / 0 / 13 |
| EL | 854607 / 0 / 115 | 877650 / 0 / 11 | 2472168 / 0 / 127 | 48948 / 0 / 44 | 251540 / 0 / 13 |
| JA | 820896 / 0 / 41 | 1178393 / 0 / 32 | 3037839 / 53807 / 231 | 49756 / 0 / 44 | 285030 / 0 / 24 |
| KD | 251379 / 0 / 38 | 898901 / 0 / 94 | 1392450 / 0 / 111 | 18093 / 0 / 44 | 81730 / 0 / 19 |
| KL | 732513 / 0 / 41 | 932067 / 0 / 99 | 2317363 / 0 / 111 | 49117 / 0 / 44 | 205050 / 0 / 23 |
| RU | 900099 / 0 / 114 | 884904 / 0 / 17 | 2603384 / 0 / 127 | 47193 / 0 / 44 | 302234 / 0 / 20 |

The ink check projects visible text rows in the detail rectangle x 608–1424 and y 220–831. It compares the top, height, start, end and width of each band at a tolerance of one pixel (green below 176 in light looks, above 112 in dark). It includes partial lines clipped at the viewport. It checks position indirectly. Individual glyph outlines and typographic baselines were not measured separately. Exceptions are identified above. The largest deviations for each affected frame follow.

| Look | Frame | C# rows | Rust rows | Flagged | Top | Height | Start | End | Width |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| AR | 8 | 20 | 20 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 12 | 17 | 17 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 13 | 17 | 17 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 23 | 16 | 16 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 24 | 16 | 16 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 35 | 17 | 17 | 1 | 0 | 0 | 1 | 1 | 2 |
| AR | 42 | 16 | 16 | 1 | 0 | 0 | 0 | 5 | 5 |
| AR | 52 | 22 | 22 | 1 | 0 | 0 | 0 | 5 | 5 |
| JA | 6 | 15 | 15 | 1 | 0 | 0 | 0 | 11 | 11 |
| JA | 7 | 15 | 15 | 2 | 0 | 0 | 1 | 15 | 15 |
| JA | 43 | 15 | 15 | 2 | 0 | 0 | 1 | 15 | 15 |
| KD | 50 | 16 | 16 | 1 | 0 | 0 | 1 | 1 | 2 |

## Per frame

Each entry is before → after in pixels. The number in parentheses is the signed change in scrollbar thumb end y relative to C# in the final image. This is the end of the bright centerline measured at x 1487 in LTR or 12 in RTL, with a threshold halfway between thumb and track. Frames 1–3 cover the whole shared page and have no Advanced thumb.

| Frame | Page or capability | AR | EC | ED | EL |
| --- | --- | --- | --- | --- | --- |
| 0 | advanced | 244886 → 91036 (+10) | 159240 → 54654 (+8) | 211321 → 78528 (+8) | 227616 → 88542 (+8) |
| 1 | overview | 188283 → 49673 | 78332 → 25283 | 167973 → 37291 | 193562 → 54999 |
| 2 | pending | 106003 → 106003 | 75049 → 75048 | 86876 → 86874 | 106246 → 106246 |
| 3 | history | 47754 → 47754 | 32329 → 32324 | 46232 → 46232 | 51383 → 51383 |
| 4 | compat_report | 244886 → 91036 (+10) | 159240 → 54654 (+8) | 211321 → 78528 (+8) | 227616 → 88542 (+8) |
| 5 | start_with_codex | 306120 → 90580 (+11) | 229737 → 51556 (+10) | 275874 → 75207 (+10) | 294301 → 86504 (+10) |
| 6 | crash_restart | 314387 → 93514 (+14) | 230798 → 56197 (+12) | 282023 → 80181 (+12) | 300418 → 90394 (+12) |
| 7 | wake_for_reset | 308784 → 91011 (+7) | 232591 → 51753 (+8) | 278936 → 75489 (+8) | 297262 → 86948 (+8) |
| 8 | every_conversation | 324058 → 96162 (+12) | 238346 → 57434 (+12) | 289749 → 81508 (+12) | 308160 → 91316 (+12) |
| 9 | queue_for_open | 308105 → 91711 (+10) | 230259 → 52612 (+9) | 276789 → 76420 (+9) | 295120 → 87782 (+9) |
| 10 | headless_run | 310729 → 91296 (+9) | 236766 → 52990 (+8) | 283423 → 76727 (+8) | 301740 → 88060 (+8) |
| 11 | other_sessions | 310667 → 91530 (+10) | 235207 → 52739 (+9) | 281944 → 76668 (+9) | 300276 → 88003 (+9) |
| 12 | marker_free_continuation | 308693 → 89802 (+11) | 232861 → 51759 (+10) | 279674 → 75335 (+10) | 297999 → 86748 (+10) |
| 13 | reset_credit | 310618 → 92536 (+75) | 233479 → 52902 (+73) | 280395 → 76922 (+73) | 298623 → 88524 (+73) |
| 14 | early_reset | 313632 → 93952 (+51) | 230257 → 57546 (+48) | 282167 → 81986 (+48) | 300493 → 91961 (+48) |
| 15 | account_auto_switch | 290927 → 90906 (+5) | 212073 → 53038 (+5) | 259014 → 76452 (+5) | 277434 → 87772 (+5) |
| 16 | window_anchor | 283069 → 86098 (+6) | 187488 → 44175 (+6) | 241374 → 68280 (+6) | 263313 → 80266 (+6) |
| 17 | parallel_dispatch | 289241 → 90254 (+10) | 210216 → 52193 (+9) | 257145 → 75638 (+9) | 275675 → 86974 (+9) |
| 18 | reset_message | 287276 → 91783 (+83) | 207199 → 53427 (+78) | 254202 → 76942 (+78) | 272632 → 88478 (+78) |
| 19 | long_reset_message | 280533 → 89014 (+16) | 192509 → 49358 (+16) | 244427 → 72839 (+16) | 263009 → 84031 (+16) |
| 20 | keep_going | 288052 → 89774 (+10) | 209157 → 51798 (+9) | 256088 → 75289 (+9) | 274604 → 86720 (+9) |
| 21 | prompt_queue | 287820 → 91142 (+27) | 205324 → 51940 (+25) | 252331 → 75300 (+25) | 270799 → 86764 (+25) |
| 22 | usage_meter | 286837 → 89914 (+8) | 206220 → 51071 (+7) | 253146 → 74510 (+7) | 271671 → 85857 (+7) |
| 23 | usage_wrap_up | 286931 → 89798 (+5) | 207662 → 51733 (+5) | 254593 → 75151 (+5) | 273104 → 86371 (+5) |
| 24 | usage_pause | 287772 → 89692 (+6) | 207754 → 51474 (+6) | 254704 → 74840 (+6) | 273208 → 86075 (+6) |
| 25 | push_notices | 300981 → 94512 (+10) | 216510 → 58580 (+9) | 268384 → 82345 (+9) | 286938 → 91647 (+9) |
| 26 | telegram_remote | 301469 → 94791 (+10) | 216824 → 59002 (+9) | 268729 → 82738 (+9) | 287296 → 91967 (+9) |
| 27 | telegram_continue | 289490 → 91822 (+15) | 201441 → 52216 (+16) | 253338 → 75634 (+16) | 271871 → 86738 (+16) |
| 28 | send_now | 285340 → 90626 (+8) | 198693 → 54259 (+7) | 250656 → 78093 (+7) | 269128 → 88065 (+7) |
| 29 | open_to_send | 289252 → 90765 (+7) | 211227 → 52731 (+7) | 258166 → 76108 (+7) | 276692 → 87369 (+7) |
| 30 | open_codex_button | 289786 → 91461 (+16) | 206689 → 55951 (+15) | 258606 → 79333 (+15) | 277123 → 89545 (+15) |
| 31 | codex_chat | 286152 → 89152 (+10) | 210788 → 51609 (+9) | 257655 → 74816 (+9) | 274596 → 86449 (+9) |
| 32 | steer_send | 288269 → 89985 (+8) | 209179 → 51664 (+7) | 256128 → 75100 (+7) | 274655 → 86407 (+7) |
| 33 | usage_analytics | 288935 → 90678 (+7) | 209932 → 52250 (+6) | 256884 → 75574 (+6) | 275368 → 86899 (+6) |
| 34 | power_after_tasks | 307925 → 90715 (+12) | 221578 → 53180 (+10) | 273911 → 77885 (+10) | 292356 → 87637 (+10) |
| 35 | empty_response | 287884 → 90067 (+13) | 212256 → 52740 (+11) | 259185 → 76199 (+11) | 277713 → 87653 (+11) |
| 36 | once_more_when_unsure | 293645 → 91201 (+14) | 210300 → 54621 (+13) | 262293 → 78297 (+13) | 280778 → 88608 (+13) |
| 37 | capacity_retry | 301684 → 94145 (+10) | 217951 → 60224 (+9) | 269948 → 83965 (+9) | 288352 → 93193 (+9) |
| 38 | model_fallback | 292730 → 92178 (+10) | 213732 → 53593 (+10) | 260720 → 76951 (+10) | 279210 → 88320 (+10) |
| 39 | compact_continue | 289798 → 90731 (+11) | 211223 → 52650 (+10) | 258168 → 76041 (+10) | 276689 → 87383 (+10) |
| 40 | codex_gave_up | 290480 → 92134 (+14) | 203628 → 54566 (+14) | 255566 → 78302 (+14) | 274066 → 88581 (+14) |
| 41 | goal_continuation | 287177 → 89921 (+7) | 208291 → 51731 (+5) | 255281 → 75056 (+5) | 273751 → 86298 (+5) |
| 42 | subagent_parent | 292632 → 91868 (+11) | 214279 → 53259 (+10) | 261255 → 76662 (+10) | 279674 → 88026 (+10) |
| 43 | sign_in_retry | 301886 → 94417 (+14) | 215264 → 56494 (+13) | 267227 → 80456 (+13) | 285511 → 90326 (+13) |
| 44 | unknown_failure_budget | 307316 → 97445 (+29) | 218532 → 62148 (+27) | 270390 → 86196 (+27) | 288608 → 95225 (+27) |
| 45 | silent_continuation | 287504 → 90101 (+14) | 209719 → 52006 (+12) | 256605 → 75471 (+12) | 274796 → 86849 (+12) |
| 46 | status_feed | 286229 → 90713 (+11) | 204575 → 54854 (+11) | 256421 → 78523 (+11) | 274691 → 88875 (+11) |
| 47 | account_switch | 287188 → 89873 (+4) | 208723 → 51661 (+4) | 255609 → 74957 (+4) | 273821 → 86258 (+4) |
| 48 | idle_update_check | 288155 → 89864 (+12) | 192147 → 51906 (+10) | 248835 → 76572 (+10) | 268610 → 86560 (+10) |
| 49 | fleet_view | 293937 → 92454 (+12) | 211021 → 56659 (+10) | 262874 → 80585 (+10) | 281104 → 90391 (+10) |
| 50 | structured_rules | 305467 → 96149 (+10) | 218998 → 61859 (+10) | 270847 → 85720 (+10) | 289051 → 94827 (+10) |
| 51 | local_api | 305928 → 96911 (+8) | 220403 → 62262 (+7) | 272211 → 86521 (+7) | 290443 → 95129 (+7) |
| 52 | local_api_actions | 292746 → 93595 (+16) | 207081 → 56049 (+14) | 258944 → 79780 (+14) | 277146 → 90042 (+14) |
| 53 | local_api_lan | 285762 → 89816 (+14) | 202996 → 52502 (+14) | 254848 → 76265 (+14) | 273087 → 87014 (+14) |

| Frame | Page or capability | JA | KD | KL | RU |
| --- | --- | --- | --- | --- | --- |
| 0 | advanced | 241444 → 104343 (+9) | 153041 → 50768 (+8) | 223671 → 82505 (+8) | 238029 → 92709 (+7) |
| 1 | overview | 195756 → 58968 | 72882 → 22424 | 188710 → 50877 | 202461 → 58939 |
| 2 | pending | 114145 → 114145 | 77097 → 77097 | 106484 → 106484 | 107565 → 107565 |
| 3 | history | 62169 → 62169 | 31123 → 31123 | 53280 → 53280 | 53706 → 53706 |
| 4 | compat_report | 241444 → 104343 (+9) | 153041 → 50768 (+8) | 223671 → 82505 (+8) | 238029 → 92709 (+7) |
| 5 | start_with_codex | 310021 → 104019 (+10) | 225597 → 50767 (+10) | 294930 → 83370 (+10) | 303229 → 90663 (+9) |
| 6 | crash_restart | 318800 → 107635 (+12) | 228012 → 54937 (+12) | 302171 → 83800 (+12) | 315850 → 95553 (+10) |
| 7 | wake_for_reset | 314410 → 107695 (+8) | 222494 → 47400 (+7) | 291955 → 80477 (+7) | 308293 → 91506 (+6) |
| 8 | every_conversation | 322730 → 112108 (+12) | 234524 → 57503 (+12) | 309035 → 87743 (+12) | 322965 → 99129 (+11) |
| 9 | queue_for_open | 308664 → 103152 (+10) | 224454 → 50565 (+9) | 293957 → 83350 (+9) | 303322 → 91222 (+9) |
| 10 | headless_run | 314803 → 103448 (+8) | 232187 → 51321 (+8) | 301900 → 83480 (+8) | 310946 → 91643 (+7) |
| 11 | other_sessions | 312644 → 103148 (+9) | 229216 → 50481 (+9) | 298963 → 83208 (+9) | 310755 → 91783 (+9) |
| 12 | marker_free_continuation | 310516 → 101710 (+11) | 226962 → 49694 (+10) | 296701 → 81879 (+10) | 308879 → 91048 (+9) |
| 13 | reset_credit | 314341 → 104955 (+80) | 226881 → 49730 (+72) | 296787 → 82403 (+72) | 312071 → 93458 (+65) |
| 14 | early_reset | 317447 → 110285 (+48) | 225275 → 55335 (+48) | 300323 → 84571 (+48) | 314692 → 97813 (+45) |
| 15 | account_auto_switch | 290173 → 103126 (+5) | 206101 → 51068 (+5) | 276191 → 83591 (+5) | 289637 → 92335 (+3) |
| 16 | window_anchor | 273506 → 90706 (+6) | 181215 → 39233 (+6) | 261877 → 75154 (+6) | 277494 → 84500 (+5) |
| 17 | parallel_dispatch | 290160 → 103026 (+10) | 203635 → 49556 (+9) | 274000 → 81724 (+9) | 285157 → 90805 (+9) |
| 18 | reset_message | 285927 → 104618 (+81) | 201570 → 50981 (+77) | 271739 → 82806 (+77) | 283939 → 92824 (+70) |
| 19 | long_reset_message | 269654 → 95980 (+17) | 185963 → 46405 (+16) | 261278 → 78741 (+16) | 272359 → 89157 (+15) |
| 20 | keep_going | 287806 → 103767 (+9) | 203677 → 49496 (+9) | 273911 → 81786 (+9) | 285172 → 90321 (+9) |
| 21 | prompt_queue | 284066 → 103403 (+27) | 201003 → 49926 (+25) | 271221 → 82243 (+25) | 282368 → 91074 (+20) |
| 22 | usage_meter | 285396 → 101783 (+8) | 200896 → 48614 (+8) | 271292 → 81323 (+8) | 283036 → 90341 (+7) |
| 23 | usage_wrap_up | 286690 → 103775 (+5) | 202615 → 49743 (+5) | 272852 → 82064 (+5) | 284254 → 90731 (+4) |
| 24 | usage_pause | 287029 → 101806 (+7) | 203011 → 49788 (+6) | 273273 → 82205 (+6) | 283661 → 90274 (+5) |
| 25 | push_notices | 299801 → 110701 (+10) | 208914 → 57245 (+10) | 283935 → 86897 (+10) | 298093 → 98474 (+9) |
| 26 | telegram_remote | 305707 → 112850 (+10) | 215096 → 61098 (+9) | 290333 → 88268 (+9) | 296696 → 98303 (+8) |
| 27 | telegram_continue | 286973 → 101856 (+16) | 198922 → 50361 (+16) | 274198 → 81602 (+16) | 281120 → 92047 (+14) |
| 28 | send_now | 282327 → 105223 (+8) | 193748 → 53653 (+8) | 268863 → 82714 (+8) | 278775 → 92602 (+6) |
| 29 | open_to_send | 290216 → 103286 (+7) | 203947 → 49795 (+7) | 274046 → 82006 (+7) | 285133 → 91308 (+6) |
| 30 | open_codex_button | 288764 → 105735 (+15) | 200850 → 53563 (+15) | 276093 → 84061 (+15) | 284489 → 92419 (+13) |
| 31 | codex_chat | 289113 → 102741 (+9) | 201934 → 45839 (+9) | 270249 → 79134 (+9) | 284048 → 90259 (+9) |
| 32 | steer_send | 288778 → 102277 (+8) | 202442 → 48962 (+7) | 272761 → 81615 (+7) | 283988 → 90554 (+6) |
| 33 | usage_analytics | 288802 → 101822 (+7) | 203223 → 49079 (+6) | 273390 → 81290 (+6) | 283714 → 90779 (+5) |
| 34 | power_after_tasks | 302114 → 102000 (+12) | 209988 → 49324 (+12) | 285314 → 80569 (+12) | 307766 → 92176 (+9) |
| 35 | empty_response | 292159 → 103632 (+11) | 207233 → 50241 (+12) | 277451 → 82628 (+12) | 287545 → 91598 (+11) |
| 36 | once_more_when_unsure | 295957 → 107822 (+13) | 209632 → 55634 (+13) | 284853 → 84749 (+13) | 293377 → 94109 (+11) |
| 37 | capacity_retry | 305038 → 112116 (+9) | 215354 → 59760 (+9) | 290575 → 88001 (+9) | 297882 → 99111 (+8) |
| 38 | model_fallback | 294591 → 105318 (+10) | 207718 → 49962 (+10) | 278074 → 82231 (+10) | 291563 → 93246 (+9) |
| 39 | compact_continue | 290847 → 104268 (+10) | 206267 → 51059 (+10) | 276427 → 83004 (+10) | 289174 → 92149 (+8) |
| 40 | codex_gave_up | 288004 → 104666 (+14) | 198624 → 52626 (+14) | 273871 → 83524 (+14) | 286139 → 92423 (+13) |
| 41 | goal_continuation | 289046 → 103094 (+6) | 197308 → 47041 (+5) | 267431 → 80145 (+5) | 285382 → 91111 (+5) |
| 42 | subagent_parent | 291762 → 102126 (+11) | 208958 → 50891 (+10) | 279176 → 82633 (+10) | 293175 → 92614 (+9) |
| 43 | sign_in_retry | 303910 → 116018 (+14) | 213689 → 57454 (+13) | 288694 → 85713 (+13) | 301049 → 98373 (+11) |
| 44 | unknown_failure_budget | 309398 → 119418 (+29) | 216402 → 63644 (+28) | 291247 → 90808 (+28) | 297256 → 98910 (+25) |
| 45 | silent_continuation | 288822 → 102709 (+13) | 202784 → 49289 (+13) | 272682 → 81508 (+13) | 285201 → 90388 (+11) |
| 46 | status_feed | 286359 → 105104 (+11) | 198353 → 52075 (+11) | 273255 → 82960 (+11) | 283975 → 91229 (+10) |
| 47 | account_switch | 287181 → 102003 (+4) | 202425 → 49464 (+4) | 272428 → 82195 (+4) | 285567 → 90877 (+2) |
| 48 | idle_update_check | 284050 → 102751 (+10) | 189754 → 50021 (+10) | 271037 → 80953 (+10) | 280965 → 92086 (+10) |
| 49 | fleet_view | 292529 → 106092 (+12) | 204518 → 53486 (+12) | 279597 → 83271 (+12) | 294162 → 95488 (+9) |
| 50 | structured_rules | 309522 → 119726 (+10) | 217391 → 62656 (+9) | 292374 → 90212 (+9) | 297844 → 98631 (+8) |
| 51 | local_api | 309985 → 119246 (+8) | 218540 → 62879 (+8) | 293390 → 89704 (+8) | 299493 → 99008 (+6) |
| 52 | local_api_actions | 292483 → 107752 (+15) | 201796 → 52458 (+14) | 276585 → 83050 (+14) | 287885 → 93575 (+13) |
| 53 | local_api_lan | 282573 → 100731 (+13) | 196269 → 48915 (+13) | 271182 → 79737 (+13) | 285113 → 92369 (+12) |

