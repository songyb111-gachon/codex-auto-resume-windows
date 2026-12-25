# FIXLED

Scope is LED1 and LED2 on the Windows worktree. All checks use isolated homes,
offline builds and in-memory or off-screen surfaces. No live installation or
desktop capture is part of this pass.

## Behaviour and regression evidence

1. Field menus use one car-ui presenter, row item providers and the tray's
   layer input routing. The client chooses a field by pointer or focus, tracks
   without holding the tree, and returns through the page's change path.
   WM_CONTEXTMENU is the single opening signal including Apps and Shift+F10.
   High contrast keeps native tracking. The native disabled-command test moved
   with the code. Dropping the drawn entries left one node instead of nine in
   ledger_edit_tree. Forcing the menu down broke ledger_edit_place (380 vs
   180). Both restored, eight menu tests passed. Standard and advanced checks
   compiled. Live focus transfer and screen-reader speech were not exercised.
   ledger_page_editor_returns_only_to_the_asked_field failed on a missing
   request when the page dropped it, then passed for pointer and keyboard.

2. Only the tray outer body uses a flat card and line. The old lifted card
   produced 15,229 differing bytes in ledger_tray_has_only_its_fill_and_hairline.
   Light and dark now match a direct fill and edge, and row cards stay raised.
   All nine menu tests passed.

3. Host samples motion on opening and after the icon has consumed a session
   change. The old clock reported All instead of OnceOnly in both
   ledger_hold_at_open and ledger_hold_after_session. Both passed after the
   change, including unknown saver state and independent lock/disconnect.
   The tests replace Explorer and power inputs, using a message-only waker.

4. One stack deadline, 500 ms after the last successfully admitted card,
   compares the earliest sample with one fresh sample. Only filtered class
   names and the process basename enter CardStack's wording. No extra timer
   thread. Suppressing the line broke ledger_focus_names and removing the
   deadline broke ledger_focus_deadline. Both passed restored. No real
   foreground window or process list was inspected.

5. The owner sees presses before hit testing and before floating lists eat
   events. Its focus cue gates button, link and combo rings without moving
   focus. A key restores the cue. Reinstating the per-control-only decision
   failed ledger_ring_follows_presses_even_outside_the_control. Restored,
   it passed for all five buttons and double presses.

6. audit walks visible auto-height Wrap children, accounting for top and
   bottom padding and the one-DIP tolerance. Checks::tree carries the
   dialog track limit into the text-line check while still checking names.
   ledger_audit_wrap_and_held_line failed separately without flow and without
   the limit. Restored it passed, including a control with a missing name.
   Pending and History layout matrices passed across the existing catalogs.

7. Dialog keeps one measurement for its fixed theme and heading face,
   text, text factor, scale, direction, effective width, height and close
   geometry. A fitting title ignores spare width. Disabling reuse made
   ledger_title_scan_only_when_ink_can_move count six scans instead of one.
   A first test expected equal clipped widths across DPI reflow. They were
   377 and 376 pixels, so it now checks DPI reuse on fitting text and
   separately checks clipped widths. Passed.

## Ledger evidence

The table records in-crate checks. A passing row covers the named boundary,
not a live Explorer or assistive-technology session.

| ID | Verdict | Test |
| --- | --- | --- |
| host_popup_motion_held-9 | PASS | `ledger_hold_after_session, ledger_hold_at_open` |
| gui_dialog_icons-4 | PASS | `ledger_owned_dialog_has_no_taskbar_button` |
| gui_edit_menu-7 | PASS | `ledger_availability_never_opens_the_clipboard` |
| gui_theme-16 | PASS | `ledger_settings_boolean_faces` |
| gui_theme-17 | PASS | `ledger_settings_boolean_faces` |
| gui_v0626_window_fixes-1 | PASS | `ledger_busy_cursor_hands_disabled_hit_to_windows` |
| host_shell-3 | PASS | `ledger_core_companion_is_absolute_and_searches_only_beside_it_and_system32` |
| host_icon_act-1 | PASS | `ledger_commands_and_failure_seen` |
| host_icon_menu-1 | PASS | `ledger_menu_retry_and_hover` |
| host_menu_opening_motion-1 | PASS | `ledger_open_close_reverse_and_reduced` |
| host_opener-1 | PASS | `ledger_commands_and_failure_seen` |
| host_shape-5 | PASS | `ledger_menu_retry_and_hover` |
| host_shape-7 | PASS | `ledger_tip_public_surface, ledger_tip_lifecycle_has_no_action` |
| surface_windows-3 | PASS | `ledger_tip_lifecycle_has_no_action` |
| surface_windows-5 | PASS | `ledger_menu_lifecycle` |
| failure_seen-3 | PASS | `ledger_commands_and_failure_seen` |
| menu_opening_motion-1 | PASS | `ledger_open_close_reverse_and_reduced` |
| tray_menu_fallbacks-1 | PASS | `ledger_menu_english_fallback` |
| host_card_layers-1 | PASS | `ledger_card_light_and_cut_shadow` |
| host_icon_tick-1 | PASS | `ledger_flyout_gates_frames` |
| host_look_scans-2 | PASS | `ledger_day_only_in_live_soft_surfaces` |
| host_numbers-1 | PASS | `ledger_minute_and_whole_numbers` |
| host_numbers-2 | PASS | `ledger_minute_and_whole_numbers` |
| host_numbers-3 | PASS | `ledger_minute_and_whole_numbers, ledger_numbers_failure_does_not_break_actions` |
| host_popup_access-1 | PASS | `ledger_names_every_locale, ledger_popup_countdown, ledger_popup_fit_and_held_scene` |
| host_popup_card_still-1 | PASS | `ledger_popup_lone_omits_just_the_shadow, ledger_card_light_and_cut_shadow` |
| host_popup_motion_held-3 | PASS | `ledger_popup_fit_and_held_scene` |
| host_popup_motion_held-5 | PASS | `ledger_card_light_and_cut_shadow` |
| host_popup_motion_held-6 | PASS | `ledger_held_switch_reaches_its_target_now` |
| surface_parity-9 | PASS | `ledger_icon_bgra_matches_reference` |
| surface_parity-16 | PASS | `ledger_card_light_and_cut_shadow` |
| surface_windows-4 | PASS | `ledger_popup_fit_and_held_scene` |
| card_shadow_under_body-1 | PASS | `ledger_card_light_and_cut_shadow` |
| popup_access-1 | PASS | `ledger_names_every_locale, ledger_popup_countdown, ledger_popup_fit_and_held_scene` |
| popup_card_still-1 | PASS | `ledger_popup_lone_omits_just_the_shadow` |
| tray_overflow_open-1 | PASS | `ledger_overflow_flyout, ledger_flyout_gates_frames` |

### Fault injection for the table

Each group ran with the named decisions changed, then with them restored.

- Removing the dialog owner, opening the clipboard during availability,
  reversing the disabled cursor guard, changing the DLL name and switching
  the notify row family each broke the respective owner, clipboard, cursor,
  companion and Settings checks.
- Reversing overflow visibility, allowing frames while hidden and shifting
  the icon by one frame broke the flyout and reference checks. The latter
  compares the BGRA bytes before HICON conversion via FNV-1a against four
  Python IconFrames samples.
- Changing FailureSeen to MarkSeen, changing the pause command, treating
  foreground refusal as permanent, showing a tip on movement and changing
  the English fallback broke command, hover, retry and wording checks.
- Jumping the closing alpha, skipping layer closing and adding a public tip
  method broke animation, menu lifecycle and tip checks.
- Delaying the minute boundary, zeroing popups and dropping recovery from a
  failed post broke posting, exact JSON and subsequent action delivery.
- Reversing the Classic gate, cutting the wrong shadow pixels, painting
  the lone shadow, animating a held light, ticking a held scene and easing
  a held switch broke the respective surface checks.
- Re-fitting an open popup changed 1.75 to 1.0. Swapping the switch label
  returned Turn on instead of Turn off. The original countdown raised a
  Value property event on 0:42 to 0:41. Popup read-only notes now expose the
  latest value without those events. Name changes still raise events.
- Restored tray and platform ledger filters passed 19 and 7 tests respectively.

### First full run

car-tray, car-ui and car-installer passed 449 tests together. Five car-ui
tests marked ignored remained out (hidden_sessions, pop_out_windows_are_separate_and_never_shown,
write_the_pictures, every_state_is_one_picture_in_every_room and record).
The hidden-window checks require the GUI lock and the writers are outside
this task. No screenshots were taken. Against the unmodified tree the
off-screen Dashboard jobs produced 144 PNGs across eight looks. The
aggregate SHA-256 was 7afb233286132a00fe35556428def11b70faacd81c2566b9782b38d4f68f67c8.
The jobs reported "No timeline answer for the selected record" on every look.

### Menu routing follow-up

The same owner cue now reaches the nested edit layer. Suppressing its
press failed ledger_edit_tree. Removing the installer context-event gate
failed ledger_notes_menu_opens_once_at_the_caret_or_pointer, with an
extra Notes command on key down. Both passed again restored. The hidden
window input suite already sends keyboard WM_CONTEXTMENU in acts.rs.
The advanced field test ledger_field_menu_respects_the_pointer_and_leaves_the_hourly_timer_alone
failed twice. First the focused number received a right click on empty
ground. With that fallback removed, opening its menu still rescheduled
the hourly limit. Pointer targeting now requires a hit. The page separates
requests, applied edits and non-menu input so opening alone does not
schedule writes.

All 18 advanced controls tests passed after the separation. The first
Python structural pass errored on Rust test-only syntax. A clipboard probe
is now an assertion statement, and the instrumentation for the title scan
is a thread-local counter outside the struct. The source reader then
parsed every changed Rust file. No scanner or Python test changed.
Standard Clippy with warnings denied passed all targets in the five
affected packages.

### Off-screen comparison with the supplied C# references

surfaces.py covered all 168 cases. No plan or size differences. The card
pass deferred the unused popup renderer. The script contains no menu case.
The tray menu instead has the direct fill-and-line comparison in item 2.

| Surface | Cases | Different pixels | Over 16 | Largest |
| --- | ---: | ---: | ---: | ---: |
| Popup | 70 | 2875287 | 280300 | 155 |
| Tip | 84 | 941065 | 88260 | 112 |
| Card | 14 | 341607 | 22974 | 122 |
| Same modified cards repeated | 14 | 341606 | 22972 | 122 |
| Cards built from this branch before FIXLED | 14 | 341608 | 22978 | 122 |

Popup and tip totals equal STEP-FIXINST2. Both card runs were closer to
C# than the current baseline run. The modified rerun equalled STEP-FIXINST2.
The exact cause of the slight variation is unknown. The reference build
used only the reverse of the working diff in src/rust/crates. All source
bytes were restored and the diff checked before comparing.

D:/car-v0629-ref/against.py rendered 144 Dashboard frames. The first
baseline hash above differed. A second independent baseline build and
the modified build produced identical PNGs across all 144 frames
(aggregate SHA-256 096decbb4d4cd78a4e594dc2a9fa0e74cbe836feaf99efb84c669616f7b07ec2).
Both of those runs differed from C# on 6,854,538 of 200,232,000 pixels,
with the same existing Timeline note and all eight jobs exiting zero.

Final filtered unit run after the probe changes passed 35 tests (platform 7,
tray 19, UI 7 and Dashboard 2). The extra Windows message test
the_pointer_and_the_keys_are_told_in_dips stayed ignored as marked for the
GUI lock. Installer routing was exercised in its separate input target.
The advanced workspace passed cargo check --locked --all-targets.

The rerun of test_rust_structure, test_rust_panic_boundaries,
test_rust_deep_threads and test_repeat_coverage passed all 86 tests.
check_groundwork.py passed for 21 standard and 6 advanced crates.

Both workspaces passed cargo fmt --all -- --check. Rebuilt the local
Dashboard, tray and setup renderers from the restored final tree.
The additional installer/against.py pass rendered all 154 frames. C#
comparison found 3,606,110 differing pixels of 124,740,000, 17 above
STEP-FIXINST2 and below the 3,608,145 it quotes for W4A-2. There was no
same-run unmodified installer comparison, so that small difference
remains unexplained.
