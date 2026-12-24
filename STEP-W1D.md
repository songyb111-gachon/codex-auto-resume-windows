# W1d · Caption, dialogs and layout checks

The Rust code is for the coming windows only. The C# window and its pictures stay as they are.
The common parts in OUR-CONTROLS are CaptionButton, CaptionAccessible, SoftDialog,
TitleRowPanel and DialogVeil. The main session can attach the commit to those rows after review.

## Connect a window

* Give `chrome::framed(theme)` to the platform plan. The render job's default
  `Window::cut` now calls `chrome::cut`. The live rim and the still use the same shape
  and edge through `Rim::cut_still`. A round cut takes its radius in device pixels.
* Pass the hero card, DPI, flow and two measured line heights in pixels to `chrome::header`.
  Place the light and `chrome::titles` in the returned boxes. The titles keep the full spoken
  words when they draw an ellipsis. Add the page's interactive rectangles to `caption.solid`
  and call `Window::set_caption` again after every layout. The platform hit test leaves
  caption drag, double click, snap layouts and the system menu to Windows.
* Use one `CaptionButton` per command. Call `refresh` on creation and stance changes for
  Restore and the Windows menu words. Use `dress` on a theme or scene change, with the
  colour from `under_glyph` for a scene. Activation alone has no separate C# palette.
  Send non-client looks to `non_client`, client input to `Control::handle` and only
  client or accessibility invocations to `Window::act`. Clear hover and capture on loss.
  W1c can take the deadline and words from `tip_at`. Leave the snap flyout to Windows.
* Give the taskbar its own deadline. Call `TaskbarMark::follow` on status changes and
  `update` even while covered. Reapply the taskbar dress on a day change. Pass the host's
  clock, motion policy and visibility information. No control opens settings or polls time.
* Wrap W1b controls in `chrome::Spoken` when adding them to a tree. This translates
  `Control::access` to `Widget::said` and keeps the number editor's own provider.
  The caption is invokable and reachable through the window menu, outside the Tab loop.

## Connect a dialog

1. Keep a `dialog::Queue` per owner. Ask with the current focus and keep the returned
   ticket for asynchronous completion. Only open the front item when visible.
   A second request waits in order. A stale ticket cannot dismiss its successor.
2. Give `Dialog::build` the translated `Prompt`, matching typesetter, measurements,
   flow and theme. Titles and body text are literal. Supply both button words, including
   any mnemonic markers and the local alternative to a duplicate Cancel. Call `mnemonic`
   with the keyboard layout's translated character. Doubled ampersands stay literal.
   Windows supplies the caption words when available. The host still owns keyboard cue
   visibility and underline painting.
3. Use `Notice` for a message closed with X or Esc. For `Question`, Primary accents
   the action, Plain accents dismissal and Danger draws the destructive action with the
   safe answer selected. Set `start_on_cancel` to keep the accent on a Primary action
   while putting initial focus on dismissal. Above 240 DIPs the body is a read-only
   W1a log. Route scrolling and selection to that editor.
4. For `Page`, supply the C# client dimensions before its title is added. Supply a
   maximise word for a sizable page. Put the page's rows in `body`, assign its action,
   default, cancel and focus IDs, measure again, arrange and update `room`. Recompute
   the caption after a resize. The host handles validation, custom field focus and
   multiline Enter before `Dialog::key`. Send pressed IDs to `press`. A `Wait`
   returns Done from `advance` on completion. End the matching ticket on that result.
5. `Dialog::windows` creates a hidden owned pair and holds the owner disabled. The veil
   is a click-through, non-activating layer below the dialog, omitted in high contrast.
   After painting, use `Modal::reveal` with the first `Fade::step`, then `Modal::fade`
   while moving. Minimise the queue and hide the pair on minimise. Restore only the
   current item. Rebuild the cover on bounds, DPI or theme changes. On owner close
   call `owner_closed` and drop the pair. Otherwise drop the pair on dismissal, finish
   its ticket and open the next. After the last, `restore` gives the saved node if still
   present. Check that it is enabled and return focus through the owner's router.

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

Call `audit::audit` after arranging the tree. Put the returned lines in `Checks::lines`
and add the checks below using actual device rectangles, measured ink and the page's
own semantic IDs. Use `audit::record` for a failure. The generic walk sees displayed
children, checks text room, containment, overlap, declared text contrast, target spacing,
spoken names and focus order. Expose ink and ground on custom widgets for contrast checks.
Report the IDs actually visited, including the return to the first stop, to `walk`
in both directions. The tests in `src/audit/tests.rs` and `faults.rs` plant faults.

| WindowAudit.cs lines | Rust check or work that needs a page |
| --- | --- |
| 70–535, 784–824 | Opening, changing power or watcher state and reopening require W2's fixture answers and page construction. Check each resulting tree, compare fixed controls with `stable` and audit the opening grid again. |
| 566–652 | `overview` checks measured row heights, equalisation, spare room, padding and the cap. The tree checks names and rejects display joiners in speech. |
| 697–756 | `shortest` takes the extent at the chosen height and one pixel below it. W2 supplies both layouts. |
| 838–966 | `header` checks light alignment, glow and title room. `tabs` checks gaps, order, pill fit and insets. A version moved into the hero needs the page to check its own fallback slot with `single_line` and the overlap walk. |
| 1018–1080 | Start and Pause share a fixed position checked with `stable`. `header` checks the caption group. The retained painter draws caption buttons last within their row. There are no sibling HWNDs to bring forward. |
| 1090–1212 | `dialog` checks strip, title, X, optional maximise, paint order, balanced ink, card and foot. DirectWrite ink replaces scanning a WinForms bitmap for the first letter. |
| 1319–1381 | `pin` takes the card interior, side, button and visible ink boxes. Supply measured ink rather than a padded label rectangle. |
| 1412–1610, 2083–2097 | The tree walk covers child bounds and fit. Use `page` for permitted scrolling, `flow` for unused bands, `combo` for field height and widest choice and `list` for card, columns, headings and direction. There is no native list child to clip separately. |
| 1611–2082 | W2 must load the version, history, period, diagnostic and watcher examples. Exercise invalid period ordering, the wide history row, missing facts, long unbroken words, alternate choices and changed replies. Check these trees with the same primitives. Their business results need the pages and fixture reader. |
| 2116–2169 | Desktop maximum track limits apply to a real WinForms window. The in-memory layout takes the requested dimensions directly. |
| 2170–2319 | Pair rigid slots by stable, unique IDs in `mirror` with the same words and opposite flow. Use `dialog` on each title separately for the first letter bearing. The tree mirrors once, with no WinForms docking or native RTL reversal to undo. |
| 2321–2366 | Use `single_line` for words that must fit without wrapping. The tree checks content size and spoken names. |

## Evidence and remaining comparisons

* `cargo test -p car-ui --example gallery` uses only memory. Four groups exercise
  buttons, selectors, fields and indicators. Add list and pop-out groups in `Page::pages`
  when available. The gallery compares the control routes with the accessibility tree,
  walks both ways and samples hover and press against the brand curve. It covers Soft,
  Classic and Plain in light, dark and high contrast, en/ar/he/fa and five scales.
  `audit::faults::catalogs` measures a localized question, audit and both keyboard
  walks in all 22 languages at each scale. This measures one dialog, not a whole dashboard.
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
  ignored `ui::window::modal::checks::held_until_drop` (never shown), the existing
  hidden-window and UI Automation suites and the main session's picture jobs separately.
  Check snap hover, drag, double click, Alt+Space, clipped title margins, Narrator,
  taskbar motion while covered, owner focus, veil stacking, monitor changes and a wait
  ending during minimise in the integrated host. No shipping entry point was changed.
