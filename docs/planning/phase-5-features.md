# Phase 5: the features to decide on

Eighteen features of [Phase 5](roadmap.md#phase-5-clean-table) get a design note before they are built: the backlog features ([5i](roadmap.md#5i-backlog-features)) and the views of the program with the calculator ([5k](roadmap.md#5k-views-of-the-program-and-the-calculator)). This page is the summary. The first table says what is recommended. The list below it has every question to the owner, with the answer we propose.

> **Status.** Proposed on 2026-12-28, not read by the owner yet. Nothing on this page is built. The number of a feature leads to its note.

**How to answer.** The short way: "all as proposed", and then the numbers where you want something else, for example "D3 yes, D11 the other answer". The six questions marked **!** decide what is built at all. The others can also be answered when the feature is started.

## The features

Sizes: **S** a day or two, **M** one to two weeks, **L** several weeks, for a part-time contributor. *Now* means that the work can start beside the fault fixes. The names of the lanes are those of [the roadmap](roadmap.md#how-the-phase-is-run).

| No. | Feature | Recommendation | Size | Waits for |
|---|---|---|---|---|
| [5i-01](nc-transformations.md#note-5i-01) | Insert, remove and replace text by rule | Build | M | Now |
| [5i-02](editor-core.md#note-5i-02) | Klartext comment: the `;` behind the block number | Build | S | Now |
| [5i-03](dialect-profiles.md#note-5i-03) | Clean up line ends when a file is saved | Build the small form (at save only), or close | M | Lane app |
| [5i-04](nc-transformations.md#note-5i-04) | Combined tool list, split by tool, join programs | Build the first three steps, then decide on Join | L | Combined tool list: now. Split: lanes pos and feeds |
| [5i-05](editor-core.md#note-5i-05) | Program map with operation and step, from words in comments | Build, if your posts write such words | M | Lanes checks and dialects |
| [5i-06](program-views.md#note-5i-06) | Tool list and setup sheet to print | Build the fixed sheet; own templates only if it does not fit | S + S (own templates: M) | Lane feeds |
| [5i-07](program-views.md#note-5i-07) | Chart of axis positions and feed | **Close**: the views below answer nearly all of it | S for a small form | 5k-04 |
| [5i-08](nc-transformations.md#note-5i-08) | Check Program while you type | Build | M | Timing: now. The rest: lane checks |
| [5i-09](nc-transformations.md#note-5i-09) | Tool radius offset applied to the path | **Close** the offset path. Small form: a report of the largest radius each contour allows | M for the report | Lanes pos and dialects |
| [5i-10](nc-transformations.md#note-5i-10) | Conversion between Klartext and ISO, and ISO and ISO | **Close** the conversion of programs. Small form: copy one contour, only if you need it | M for the copy | Lanes pos and dialects |
| [5i-11](code-assistant.md#note-5i-11) | Drawings for templates and cycle parameters | Build the drawing of the hole first (86 of the 137 templates that can have one) | L; first two steps M + M | Lanes help and cycles |
| [5k-01](program-views.md#note-5k-01) | Backplot coloured by tool, feed, speed or time | Build, first of the views | M | Lanes feeds and cycles |
| [5k-02](program-views.md#note-5k-02) | Path compare: two programs over each other | Build | L | 5k-01 and lane pos |
| [5k-03](program-views.md#note-5k-03) | Operation cards: one card for each tool | Build | M | 5k-01 and 5i-06 |
| [5k-04](program-views.md#note-5k-04) | Time strip | Build | S | 5k-01 |
| [5k-05](program-views.md#note-5k-05) | Setup sheet with a picture | Build | M | 5i-06; the times also 5k-01 |
| [5k-06](calculator.md#note-5k-06) | Calculator, step 2: more cards, cutting data per tool, arcs, caliper | Build | L | Cards and factor: now. The table per tool: lanes feeds and cycles |
| [5k-07](calculator.md#note-5k-07) | Calculator, step 3: your own cards, fits, threads | Build without a form editor | M + S + M + S | Now |

## The order

1. **Now, beside the fault fixes:** 5i-01, 5i-02, the combined tool list of 5i-04, the timing of 5i-08, steps 1 to 4 of 5k-06, 5k-07.
2. **After the lanes app, checks, dialects and help:** 5i-03 (app), 5i-08 (checks), 5i-05 (checks and dialects), 5i-11 (help and cycles).
3. **After the lanes feeds and cycles:** 5i-06 and 5k-01. They come before the other views, because the others use their data. The rest of 5k-06 follows (its arcs also wait for the lane pos).
4. **After 5k-01:** 5k-04, then 5k-03 and 5k-05 (both also need 5i-06), then 5k-02 (also the lane pos).
5. **After the lanes pos and feeds:** the report and the split of 5i-04. Join is last.
6. **Last, if you want them:** the small forms of 5i-09 and 5i-10 (lanes pos and dialects), and the Z line of 5i-07 (after 5k-04).

Three pieces of code are used by several features, and are built once: the reading of feed, speed and time for each move (5k-01, then 5k-02 to 5k-06), a report that a command gives back without showing it (5i-06, then 5k-03 and 5k-05), and the service for several documents (5i-04).

## The questions

### What is built at all

| | | Question | Proposed answer | The other answer |
|---|---|---|---|---|
| D1 | **!** | 5i-03: do you know a control or a transfer program that stumbles over blanks at line ends or a missing last line end? | If yes, build it (at save only, off by default) | If no, close it. Nothing is lost |
| D2 | **!** | 5i-04: is Join wanted? | Decide after Split has run on your programs | Without Join, Append File stays, which does not look at what is in force |
| D3 | **!** | 5i-07: do you check depths by reading Z in program order? | No: close the chart | Yes: one Z line in the time strip (S) |
| D4 | **!** | 5i-09: is the offset path closed? If yes, do you want the report "radius at most" for each compensated contour? | Closed. Build the report, it is not urgent. If you never ask "does the next larger cutter still go into this program", close all of it | The offset path needs the rules of each control copied, and the result is right for one radius only |
| D5 | **!** | 5i-10: is the conversion of programs closed? If yes, do you move contours of old programs, without a CAM file, between a TNC and a G-code machine? | Closed. Build the contour copy only if you do this; otherwise close all of it | A post-processor for each pair of controls, with errors that show at the machine |
| D6 | **!** | 5k-07: is it enough to edit a card file of your own in gEdit, without a form for it? | Yes | A form editor for fields and formulas, one more M |

### How it behaves

| | Question | Proposed answer | The other answer |
|---|---|---|---|
| D7 | 5i-01: when tool numbers are remapped, should gEdit also offer to change `H` and `D`? | No, warn only | gEdit must know which offset belongs to which tool, and a program does not always say |
| D8 | 5i-01: regular expressions in the mapping file? | Not in the first version | More powerful, but a wrong expression in a file is hard to see |
| D9 | 5i-02: comment a `CYCL DEF` over several lines? | Refuse. To do more we need a try on a control: what does it make of such a block with `;` on every line, and on the first line only? | Without the try, gEdit would guess |
| D10 | 5i-02: Heidenhain DIN/ISO too? | No, Klartext only | Needs a proof of where the `;` stands in the file |
| D11 | 5i-03: is a profile of your own the only place to switch it on? | Yes | A general setting is quicker to find, but also touches programs of other controls |
| D12 | 5i-04: may a split program get a spindle start (`S1500 M3`) that stood above the tool call? | No: refuse, and name the block to move | More lathe programs can be split, but gEdit starts a spindle where nobody wrote it |
| D13 | 5i-05: where are the words for operation and step set? | In the profile | One list for all controls: the words of one post then apply everywhere |
| D14 | 5i-05: tool outside, operation and step below it? | Yes | An operation that holds several tools needs another tree and new rules for Select Tool Segment |
| D15 | 5i-06: the fixed sheet first, own templates later? | Yes | The template format comes first, and the sheet with the picture waits longer |
| D16 | 5i-06: which boxes to fill in by hand are on the sheet? | Material, clamping, zero point, notes | Any other list; it is only text on the page |
| D17 | 5i-08: are the live checks on or off for a new user? | Off in the first version | On from the start: every false finding is seen by everybody at once |
| D18 | 5i-11: only the drawing of the hole first? | Yes, decide on the rest after using it | All drawings before anyone has used one |
| D19 | 5i-11: may a template that is still "review pending" get a drawing? | Yes, once you have checked the drawing and its letters | The drawings wait for the review of all templates |
| D20 | 5k-01: what does the colour *Time* show? | The moment in the program, start to end | The duration of each move: a long move is then always the brightest |
| D21 | 5k-02: may a difference of at most 0.0005 mm count as the same move? | Yes, fixed, and counted on the screen | A program posted with four decimals for three is red and green nearly everywhere |
| D22 | 5k-02: blue for "same move, at another place in the program" and violet for "same move, other feed, speed or tool", beside your grey, red and green? | Yes | With three colours, a changed order looks removed and added at the same spot, and a changed feed is grey |
| D23 | 5k-03: where are the cards? | A panel on the left, in the place of the program map | A list under the plot, which leaves both small |
| D24 | 5k-04: where is the time strip? | At the bottom of the Backplot panel | A row over the editor: wider, but it takes height and needs its own switch |
| D25 | 5k-05: one picture or several? | One, in the view you choose | Two fixed views, which costs a second page on many sheets |
| D26 | 5k-06: are diameters and teeth kept after the program is closed? | No | A new program can have another tool under the same number, and the old diameter gives a wrong cutting speed |
| D27 | 5k-06: does gEdit take the diameter from the tool comment (`D12 END MILL`)? | No: the comment stands beside the field, you type the number | Saves typing, but the text is free, and a wrong number would look like a fact |
| D28 | 5k-07: which fits and threads, and who checks the numbers? | Common hole fits (E, F, G, H, JS) and shaft fits (e to s) to 500 mm, and metric coarse and fine, UNC and UNF; every row *verify* until you have compared it with your table book | A shorter list from your shop is less to check |
