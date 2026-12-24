# W1d · Caption, dialogs and layout checks

The Rust code is for the coming windows only. The C# window and its pictures stay as they are.
The common parts in OUR-CONTROLS are CaptionButton, CaptionAccessible, SoftDialog,
TitleRowPanel and DialogVeil. The main session can attach the commit to those rows after review.

## Connect a window

* Give `chrome::framed(theme)` to the platform plan. The render job's default
  `Window::cut` now calls `chrome::cut`. The live rim and the still use the same shape
  and edge through `Rim::cut_still`. A round cut takes its radius in device pixels.
* Give `chrome::header_at` the hero card, monitor DPI, flow, measured line heights
  and adopted text factor. Use `chrome::hero` for the light and title pair. Update the
  light's name with every headline change. The labels keep the full spoken
  words when they draw an ellipsis. Add the page's interactive rectangles to `caption.solid`
  and call `Window::set_caption` again after every layout. The platform hit test leaves
  caption drag, double click, snap layouts and the system menu to Windows.
* Use one `CaptionButton` per command. Call `refresh` on creation and stance changes for
  Restore and the Windows menu words. Use `dress` for a theme change and `scene` with the clipped
  background behind each button on every day-scene paint. Activation alone has no separate C# palette.
  Send non-client looks to `non_client`, client input to `Control::handle` and only
  client or accessibility invocations to `Window::act`. Clear hover and capture on loss.
  W1c takes the deadline and words from `tip_at` and the card bounds from `tip`. Leave the snap flyout to Windows.
* Give the taskbar its own deadline. Call `TaskbarMark::follow` on status changes and
  `update` even while covered. Reapply the taskbar dress on a day change. Pass the host's
  clock, motion policy and visibility information. No control opens settings or polls time.
* Wrap W1b controls in `chrome::Spoken` when adding them to a tree. This translates
  `Control::access` to `Widget::said` and keeps the number editor's own provider.
  The caption is invokable and reachable through the window menu, outside the Tab loop.

## Connect a dialog

1. Give `Dialog::build` a translated prompt, typesetter, measurements, flow and skin.
   Supply both answer labels, including Windows mnemonic markers. For a check use
   `with_choice` with the unchecked message in the prompt and the alternate wording in
   `Choice`. DashboardActions.cs 113–126 and 155–176 reserve both sizes before opening.
   Read `Session::checked` when handling the result. A notice has only X and Esc.
2. Use Primary for the usual action, Plain for an action with accented dismissal,
   and `start_on_cancel` when the action keeps its accent but dismissal starts focused.
   Use Danger only for a source that explicitly calls for Danger. The page supplies
   the duplicate Cancel alternative and performs validation. A writable multiline editor
   receives Enter. Connect its selection and scrolling through W1a. Supply the page's
   custom control focus and shortcut handlers and the response to installer notes.
3. Keep one `Rc<Session>` from `Session::ask` to `take(ticket)`. It owns the question,
   native pair, saved focus, progress and single answer. Only the owner and receiver
   are weak. Keep those alive in the host. Use `nested` for a question from a dialog.
   Use `Queue` only to serialize independent pending requests on the same owner.
   Give background work the live session ticket and call `advance(ticket, fraction)`.
   End-session, Close, receiver loss and owner destruction arrive through the native
   hooks. An ordinary Close cannot dismiss a running wait. Hide preserves the hold,
   stance and question. Creation of the optional veil may fail without losing the question.
4. Draw the tree using `with_dialog` and the target from `with_window`. Call `show`
   after preparing the first frame. First show re-reads the owner and its working area.
   Provide fresh monotonic time on Beat. The first fade tick redraws at zero and flushes,
   the last removes layering and redraws. Use `take_came_on` for the Advanced Editor
   cursor. Forward client and UIA activation via `Session::press`. The platform handles
   dialog keys, text, WM_SYSCHAR, focus loss and Windows cue changes. Leave Alt+Space
   to the system menu. After dismissal, pass the result of `restore` to the owner's
   focus router once foreground. Apply `deferred` scale or theme reopen after release.
5. For a page, supply C# client dimensions before the title, independent sizing and
   maximise word. Timeline uses 640 × 420 with `Sizing::Resizable { minimum: (0., 0.) }`.
   Add application rows under `body`, set default, cancel and focus IDs, and call
   `Dialog::arrange` on size or title changes. Refresh the HWND title and caption.
   Rebuild with fresh metrics on a DPI change. W1d scans the drawn heading and X
   in memory with SoftChrome.cs 263's threshold. DirectWrite and GDI can disagree
   at line breaks or bearings. Compare those with the recording plan below.

### Review disposition

Count each of the sixteen reported behavior differences, eleven audit rows and the
test-coverage paragraph once. The nominal-geometry agreement is outside this count.
Twenty-five received shared-code changes. Three require application pages, namely
the page action inventory, opening-state fixtures and the per-page business tests.
No entire finding was rejected. Two boundaries matter for interpreting the findings.

* SoftChrome.cs 2167–2174 falls back to Close only without a CancelButton. A disabled
  but present Cancel cannot be clicked. A removed one no longer supplies a cancel path.
* SoftChrome.cs 2609–2623 centres the visible frame and clamps its origin. It does
  not shrink a window to the working area. WindowAudit.cs 2116–2120 checks the
  Windows track maximum separately. WindowReopen.cs 909–914 defers owner scale
  changes while disabled. A visible veil retains its original rectangle as in
  SoftChrome.cs 2984–2989. A new reveal builds a fresh veil.

### Page inventory for W2 and later

The shared shell supplies the title, surface, frame and input rules. Each page still
needs its own data, fields and actions. The application event loop will connect these.

| C# call sites | Content the page supplies |
| --- | --- |
| DashboardActions.cs 94, 1423 | Questions, notices, optional check with both wordings measured, timeline |
| DashboardData.cs 1733, SettingsOwn.cs 250, SettingsHomes.cs 359 | Period, own value and home rename with validation |
| DashboardTools.cs 68, 258, 515, 739 | Conversation, one-time words, log search and detection report |
| DashboardOwnReport.cs 47, DashboardVersions.cs 101 | Report and install progress, including when dismissal is allowed |
| advanced/gui/AdvancedEditor.cs 254, AdvancedExamples.cs 604, AdvancedFind.cs 99, AdvancedFollow.cs 112 | Advanced-only editors, examples, search and follow |
| SettingsApp.cs 2442 and native file or folder pickers | Keep the installation error and system selectors with Windows. They use system localization and modality. |

## Run the audit on a page

Use `audit::drive` with each state below. The closure builds a real tree with the same
words and clock for both layouts. Return its `audit::audit` lines, additional `Checks`,
measured requirement, scroll extent and stable named slots in `Sample`. Keep the same
page across Resize and Return. Rebuild from the same answers for Reopen. AtHeight
probes must lay out at the supplied height. The driver finds the shortest fitting
height, checks one pixel below, compares both directions and detects changed needs.
The gallery's `example` is the small two-state implementation. Use `Match::Words` for
variable-width labels, Caption with its measured bearing for caption anchors, Fixed
for physical docking and Rigid for ordinary slots. Provide real ink and ground for
custom widgets so the tree checks contrast. Report actual IDs including the wrap to
`walk` in both directions. The gallery uses the dialog Tab router and reads back focus.

| WindowAudit.cs lines | Seat and required input |
| --- | --- |
| 70–252, 392–413 | Dashboard and Settings supply opening pages, all sections, empty and populated lists, failures, geometry and matching answers. |
| 279–329 | Power supplies supported and unsupported states and changed power replies. |
| 436–531, 566–634 | Overview supplies resize and return, row needs, card faces and actual overflow to `rows`. Skip overflowing grids. Check bottom padding only on opening. |
| 647–756 | Overview supplies each fact, the one-line measurement and available card width to `fact`. Supply real extents to the height probes. |
| 767–824 | Dashboard supplies both reopen-note layouts, including the Right now card need before and after reopening. |
| 838–860, 990–1080 | Dashboard supplies `header`, ordered caption paint records to `painted`, and the actual Right now, Start and Pause nodes to `watcher`. |
| 870–989 | Navigation supplies tabs and both version seats to `tabs`, including the padded text room and both header word rectangles for fallback. |
| 1090–1212 | All dialog seats call `track_limit` with the outer window and system maximum and `dialog` on the actual tree. The strip paints before its caption children. Every displayed ordinary button must fit its card. |
| 1288–1381 | Overview and Settings supply block, interior, control ID and side to `pinned`. The lead pin alone reserves the clear band. |
| 1412–1555 | All pages materialise visible descendants. Supply viewport, extent, vertical permission and flow needs. The walk checks the scrollbar gutter and device pixels. W1c supplies exact field height and widest combo choice. |
| 1564–1610, 2083–2097 | Pending, History and Timeline supply list and card IDs, real ground colours, column positions and heading widths to `seated`. |
| 1615–1647 | History supplies timeline rows, the selected conversation and normal and resized dialogs. |
| 1648–1719 | Diagnostics supplies log search, detection, own report, absent facts and unbroken text. |
| 1720–1740 | Versions supplies the install answers, progress and changing dismissal policy. |
| 1741–1813 | Conversation and one-time words supply real text areas, input, multiline Enter and action visibility. |
| 1814–1868 | History supplies the wide filter row, reversed dates, refusal visibility and unchanged buttons via `stable`. |
| 1869–1903 | Settings and Advanced editors supply translated choices, custom values, rejected inputs and widest alternatives, including SettingsOwn.cs 477–543. |
| 1904–2082 | Dashboard supplies the changed Codex reply, required facts, refusal words, watcher actions and their visibility. |
| 2116–2366 | All seats supply track limits, spoken names, unique slot IDs, measured caption offsets and both layouts. The walk intersects editor lines through ancestors to the first scroller. |

## Evidence and remaining comparisons

* `dialog::orders::every_order` starts at all 128 combinations of the session
  flags and exercises 17 events in 628,864 triples, checking each pair as a prefix.
  The production transition releases a stand-in pair and publishes one answer.
  Native lifetime coverage stays in the two ignored tests below.
* `cargo test -p car-ui --example gallery` uses only memory. Four groups exercise
  buttons, selectors, fields and indicators. Add list and pop-out groups in `Page::pages`
  when available. The gallery compares the control routes with the accessibility tree,
  walks both ways and samples hover and press against the brand curve. It covers Soft,
  Classic and Plain in light, dark and high contrast, en/ar/he/fa and five scales.
  `audit::faults::catalogs` measures a localized question, audit and both keyboard
  walks in all 22 languages at each scale. The measured page is a question dialog.
* `audit::caption` compares the existing C# icon cross sections in
  `tests/data/controls-of-the-c-sharp-window.txt`. The remaining geometry tests use
  the C# constants named in the tests. Complete visual parity is still unverified.
* Extend `rust/tools/record_looks.py` in the main session. Record device rectangles,
  text ink bounds, centre rows and columns of RGBA and corner alpha at 96/120/144/192/240
  DPI, 100% and 150% text, all three designs and appearances, en/ko/ar/he/fa and forced
  RTL with unchanged words. Include 800 and 1000 DIP heroes, both title lines, the light
  and glow, all four caption glyphs in both activation states, rest/hover/down/disabled,
  maximised corners, a light and dark scene and a clipped long title.
* For dialogs record the Ag line, first visible letter and last X pixel, strip, card,
  foot and button boxes, initial focus and Tab order, 300 and 420 DIP bodies, just below
  and above the 240 DIP scroll boundary, a notice, both defaults, a wrapped button row,
  a sizable timeline and a wait. Sample the veil over a 1000 × 588 owner at corners
  and centre, restored and maximised, with light/dark full alpha 51/82 and no HC veil.
  Record both fade alphas at zero, every 15 ms to completion and after a delayed tick.
* No live desktop, captures or picture recording here. Under the GUI lock run the new
  ignored `ui::window::modal::checks::held_until_drop` and `audit::dialogs::hidden_sessions` (never shown), the existing
  hidden-window and UI Automation suites and the main session's picture jobs separately.
  The PowerShell run omitted `car-ui/tests/access.rs`, `ui::access::tests` and the
  five file-producing render jobs. The existing control picture and measurement
  recordings stayed ignored. The automated draws and ink scans used memory only.
  Check snap hover, drag, double click, Alt+Space, clipped title margins, Narrator,
  taskbar motion while covered, owner focus, veil stacking, monitor changes and a wait
  ending during minimise in the integrated host. No shipping entry point was changed.

## Predicate removal proof

A temporary test build guarded each of the 94 audit check sites independently.
Each planted test ran normally first. It then ran again with exactly one reached
`require` or `report.say` site absent. Each row names a test that failed on that
removal. Source bytes were restored before running the gates. The unit of removal
is one diagnostic predicate, including its complete Boolean expression. Separate
checks cover close centring, the first column anchor, Tab order and Tab return.
This experiment does not test every possible Boolean subexpression or native paint.

| # | Location under car-ui/src | Omitted check | Test that failed |
| --- | --- | --- | --- |
| 1 | `audit.rs` 112 | text line cut by ancestor | `clipped_editor_and_gutter` |
| 2 | `audit.rs` 127 | is {ratio:.2} to 1 on its ground, needs {LEAST_CONTRAST} | `words_too_near_their_ground_are_found_unless_they_are_off` |
| 3 | `audit.rs` 164 | needs {need:.0} wide, has {wide:.0} | `clipped_editor_and_gutter` |
| 4 | `audit.rs` 168 | needs {need:.0} high, has {high:.0} | `clipped_editor_and_gutter` |
| 5 | `audit.rs` 234 | page gutter | `clipped_editor_and_gutter` |
| 6 | `audit.rs` 236 | is cut off, {} in {} | `what_reaches_past_its_holder_is_found` |
| 7 | `audit.rs` 255 | overlap | `two_things_over_each_other_are_found` |
| 8 | `audit.rs` 265 | has a display joiner in its spoken words | `display_artefacts_and_reversed_rtl_stops_are_found` |
| 9 | `audit.rs` 284 | has no name a screen reader can say | `what_has_no_name_is_found` |
| 10 | `audit.rs` 316 | crowded target | `a_small_target_is_found_only_where_it_is_crowded` |
| 11 | `audit.rs` 348 | dismissal must precede the action on screen | `title_card_and_walk` |
| 12 | `audit.rs` 363 | keyboard direction | `display_artefacts_and_reversed_rtl_stops_are_found` |
| 13 | `audit.rs` 385 | cannot be reached with the keyboard | `what_the_keyboard_cannot_come_to_is_found_unless_the_arrows_do` |
| 14 | `audit/page.rs` 84 | light misses the two rows | `hero` |
| 15 | `audit/page.rs` 91 | light column moved | `hero` |
| 16 | `audit/page.rs` 95 | light clips its glow | `hero` |
| 17 | `audit/page.rs` 96 | words cover the light | `hero` |
| 18 | `audit/page.rs` 104 | caption command missing | `hero` |
| 19 | `audit/page.rs` 115 | caption size | `hero` |
| 20 | `audit/page.rs` 116 | caption top or bounds | `hero` |
| 21 | `audit/page.rs` 120 | detail under caption | `hero` |
| 22 | `audit/page.rs` 122 | caption order or gap | `hero` |
| 23 | `audit/page.rs` 128 | caption end inset | `hero` |
| 24 | `audit/page.rs` 132 | headline too close to caption | `hero` |
| 25 | `audit/page.rs` 142 | tab row spacing | `tab_strip` |
| 26 | `audit/page.rs` 148 | first tab inset | `tab_strip` |
| 27 | `audit/page.rs` 154 | tab reading order | `tab_strip` |
| 28 | `audit/page.rs` 161 | version missing | `tab_strip` |
| 29 | `audit/page.rs` 164 | version cut short | `tab_strip` |
| 30 | `audit/page.rs` 165 | version end inset | `tab_strip` |
| 31 | `audit/page.rs` 170 | version outside header | `tab_strip` |
| 32 | `audit/page.rs` 171 | version covers header | `tab_strip` |
| 33 | `audit/page.rs` 177 | version outside tabs | `tab_strip` |
| 34 | `audit/page.rs` 179 | version covers tab | `tab_strip` |
| 35 | `audit/page.rs` 180 | version off centre | `tab_strip` |
| 36 | `audit/page.rs` 196 | no grid | `overview` |
| 37 | `audit/page.rs` 206 | card too short | `overview` |
| 38 | `audit/page.rs` 207 | card floats | `overview` |
| 39 | `audit/page.rs` 208 | unequal cards in row | `overview` |
| 40 | `audit/page.rs` 216 | grid enters padding | `overview` |
| 41 | `audit/page.rs` 217 | unused space under grid | `overview` |
| 42 | `audit/page.rs` 221 | opening band too tall | `overview` |
| 43 | `audit/page.rs` 225 | unequal rows with room to spare | `overview` |
| 44 | `audit/page.rs` 244 | button misses bottom corner | `text_and_controls` |
| 45 | `audit/page.rs` 250 | button covers words | `text_and_controls` |
| 46 | `audit/page.rs` 254 | gap above button | `text_and_controls` |
| 47 | `audit/page.rs` 262 | list off card | `text_and_controls` |
| 48 | `audit/page.rs` 267 | columns scroll sideways | `text_and_controls` |
| 49 | `audit/page.rs` 271 | column heading cut | `text_and_controls` |
| 50 | `audit/page.rs` 275 | first column anchor | `text_and_controls` |
| 51 | `audit/page.rs` 281 | column past edge | `text_and_controls` |
| 52 | `audit/page.rs` 285 | column reading order | `text_and_controls` |
| 53 | `audit/page.rs` 293 | combo height | `text_and_controls` |
| 54 | `audit/page.rs` 294 | choice cut short | `text_and_controls` |
| 55 | `audit/page.rs` 297 | page scrolls sideways | `text_and_controls` |
| 56 | `audit/page.rs` 298 | unexpected vertical scrolling | `text_and_controls` |
| 57 | `audit/page.rs` 304 | wrong shortest height | `overview` |
| 58 | `audit/page.rs` 310 | empty flow band | `text_and_controls` |
| 59 | `audit/page.rs` 313 | line clipped or wrapped | `text_and_controls` |
| 60 | `audit/page.rs` 319 | state moved a fixed control | `overview` |
| 61 | `audit/page.rs` 343 | tab walk skipped a stop | `title_card_and_walk` |
| 62 | `audit/page.rs` 344 | tab return missing | `title_card_and_walk` |
| 63 | `audit/page.rs` 346 | tab order changed | `title_card_and_walk` |
| 64 | `audit/page.rs` 351 | not mirrored | `text_and_controls` |
| 65 | `audit/page.rs` 352 | duplicate mirror key | `text_and_controls` |
| 66 | `audit/page.rs` 361 | mirror count changed | `text_and_controls` |
| 67 | `audit/page.rs` 367 | missing mirror of {name} | `text_and_controls` |
| 68 | `audit/page.rs` 375 | wrong mirror of {name} | `text_and_controls` |
| 69 | `audit/page.rs` 392 | close size | `title_card_and_walk` |
| 70 | `audit/page.rs` 393 | close centre | `title_card_and_walk` |
| 71 | `audit/page.rs` 394 | close outside strip | `title_card_and_walk` |
| 72 | `audit/page.rs` 418 | dialog title strip | `title_card_and_walk` |
| 73 | `audit/page.rs` 422 | title inset or height | `title_card_and_walk` |
| 74 | `audit/page.rs` 426 | title crowds close | `title_card_and_walk` |
| 75 | `audit/page.rs` 437 | missing or unexpected maximise | `title_card_and_walk` |
| 76 | `audit/page.rs` 443 | maximise outside title group | `title_card_and_walk` |
| 77 | `audit/page.rs` 454 | missing or buried close | `title_card_and_walk` |
| 78 | `audit/page.rs` 461 | dialog needs a strip and one card ground | `title_card_and_walk` |
| 79 | `audit/page.rs` 471 | card margins | `title_card_and_walk` |
| 80 | `audit/page.rs` 488 | button outside card | `title_card_and_walk` |
| 81 | `audit/page.rs` 496 | dialog button outside foot | `title_card_and_walk` |
| 82 | `audit/page.rs` 502 | dialog buttons above foot | `title_card_and_walk` |
| 83 | `audit/page.rs` 508 | missing title | `title_card_and_walk` |
| 84 | `audit/page.rs` 512 | unbalanced title ink | `title_card_and_walk` |
| 85 | `audit/contracts.rs` 8 | fact name wraps | `page_states` |
| 86 | `audit/contracts.rs` 14 | watcher outside card | `page_states` |
| 87 | `audit/contracts.rs` 20 | Start absent | `page_states` |
| 88 | `audit/contracts.rs` 21 | Pause beside Start | `page_states` |
| 89 | `audit/contracts.rs` 37 | caption absent or under hero | `page_states` |
| 90 | `audit/contracts.rs` 89 | wrong list ground | `page_states` |
| 91 | `audit/contracts.rs` 93 | wrong first button | `page_states` |
| 92 | `audit/driver.rs` 48 | reopening changed measured need | `page_states` |
| 93 | `audit/driver.rs` 74 | mirror holder changed | `page_states` |
| 94 | `audit/driver.rs` 102 | mirror kind changed | `page_states` |
