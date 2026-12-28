# Views of the program

Design notes for five views that read a program by its path, its tools and its time, and for the printed tool sheet two of them build on.

> **Status.** Proposed on 2026-12-28, not read by the owner yet. Nothing here is built. The recommendations and all questions are on one page: [the features to decide on](phase-5-features.md). The items are [5k](roadmap.md#5k-views-of-the-program-and-the-calculator) and [5i](roadmap.md#5i-backlog-features) of the roadmap.

## What the views share

*Proposed on 2026-12-28, not read by the owner yet.*

The views stand on [the data of the Backplot](backplot.md#the-data-contract-in-brief). It carries the moves, but no feed, no speed and no time. The fields below are added once, and every view reads them.

**Feed and speed, per move.** Built with step 1 of 5k-01.

- `seg.feed` and `seg.feedUnit`: the feed in force, as the machine reads the number, in the unit of the plot. The unit is one of: none (a rapid), per minute, per revolution, inverse time, travel time, per tooth, thread lead. A value is `null` when it is not known.
- `seg.speed` and `seg.speedUnit`: the same for the spindle: rev/min or a cutting speed.
- `seg.call` and `calls`: the tool call the move belongs to. A call has its line, its channel and the tool as Statistics and Time names it. Today the Backplot keeps the tool word as written, so `T1` and `T01` would be two tools.
- `notKnown`: line, what (feed or speed), reason. Examples: a variable, a feed stored on the machine, a number whose reading depends on a machine that is not chosen.

Today `feed_of` in `time_estimate.rs` reads the feed. That reading moves into a function that Statistics and Time and the Backplot both call.

**Time, per block.** Built with step 3 of 5k-01. A time belongs to a block and not to a move, because a dwell and a tool change take time and draw nothing. The timing rules stay where they are, in the walk of `time_estimate.rs`. The walk also writes down what it adds up, block by block. Statistics and Time and the views read the same record:

- `times.blocks`: line, tool call, the time at which the block starts, and its feed, rapid, dwell and tool-change seconds.
- `times.rows`: the rows of the Statistics and Time table, and one row more per tool call and per channel, with the times as text (`1:15.3`).
- `times.notTimed`: the blocks left out, with kind and reason. `times.missing`: the machine values that are not set.

**How the numbers agree to the last digit.** The crate adds the exact decimal numbers and rounds once, when it writes the text. A view prints only the text of a row. It uses the seconds of the blocks for widths and colours, and never prints a sum of its own. A test holds the rows equal to the cells of the Statistics and Time table. The times agree with a run over the whole program with the form left as the machine filled it in.

Path and times come in one answer, for one version of the text. The times need a second walk, so they are computed only while a view that shows them is open.

**When a machine value is missing.** The values come from the machine's [Motion data](../user/machines.md#motion-and-limits), never from what was typed in a form.

- The view shows no total and says which value is missing: *No time: the rapid rate of Z is not set for this machine.* With no machine chosen it says that.
- What does not need the value stays. Without a tool-change time, the feed time of a tool is still shown.
- A block that is not timed (a call, a roughing cycle, an unknown start, a peck cycle without its peck value, a turning axis without its rate) does not remove the total. The view then says *at least*, with the number of blocks not timed.
- As in Statistics and Time: with no top feed set, feeds are timed as written; with no kind of rapid move set, rapids are timed as straight moves, and the view says so.

**The limits of the Backplot hold for all views.**

- Everything with a time or a value is shown for one channel at a time, also where the plot itself draws all channels over each other. Times of channels are never added up.
- Only the subprogram calls that Extents follows are followed (5c-22); the lines of such a program then come once per call. A loop counts once.
- What is not drawn is listed with line and reason.
- Drawn and timed are not the same. The contour blocks of a roughing cycle and the single passes of a lathe are drawn and not timed.
- The path is as programmed: work offsets lie over each other, radius compensation is not applied, a turned rotary axis is not resolved.
- Above 20,000 lines a view follows an edit only after **Update**.
- Eleven of the thirteen dialects. Heidenhain DIN/ISO and Fagor are refused, because gEdit does not read their positions. So is a Sinumerik program that switches to the ISO dialect.

## The notes

<a id="note-5k-01"></a>

### 5k-01 Path coloured by a value

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** The Backplot gets a list **Colour**, in the panel and on the Backplot tab, group *Show*: *Kind of move* (as now), *Tool*, *Feed*, *Spindle speed*, *Time*. A legend beside the plot shows what each colour means, with the real values. The choice is kept for the session.

```
N50 G1 Z-2. F200.
N60 X80. F800.
N70 Y40. F80.
N80 X0. F800.
```

Coloured by feed, `N70` has a colour of its own, and the legend says:

| Feed, mm/min | Moves | First line |
|---|---|---|
| 80 | 1 | N70 |
| 200 | 1 | N50 |
| 800 | 2 | N60 |

- A click on a row leaves only that value in colour and draws the rest grey. A click on its line goes to the block.
- **Up to 12 values** the legend is a list, and the colours are spread evenly over it, so that `F800` and `F805` can be told apart. **More than 12** (adaptive feeds) become ten equal steps from the lowest to the highest value. The lowest and the highest value keep a row each, with the line, because that is where a wrong feed is.
- Feed, speed and time use one ramp from dark to light that also works for people who do not see red and green apart. Tools use eight clearly different colours. From the ninth tool on they repeat, the legend says so, and the click on the row separates them.
- **Tool** and **Time** colour the rapids too, still thin and dashed. **Feed** and **Spindle speed** leave them thin, dashed and grey.
- **Time** colours by the moment in the program: dark at the start, light at the end. This shows the order of the operations, which a still picture cannot show today.

**What it refuses or leaves alone.** It changes nothing in the program.

- Feeds per minute and per revolution are never put on one scale. The legend then has two parts with two ramps. The same holds for rev/min and cutting speed. Inverse time, travel time, feed per tooth and a thread lead have a row each, by name, and no scale.
- A value that is not known has its own colour and the row *not known (14 moves)*. The row opens the list of lines with the reason, for example *F#101: the feed is a variable*. It never takes the nearest colour.
- Tapping cycles are not drawn today, so their feeds are not in the legend.
- **Time** without the machine's data is refused, with the value that is missing: *No colour by time: the rapid rate of Z is not set for this machine.* With blocks that are not timed the legend says *at least 12:40, 3 blocks not timed*.
- The [limits of all views](#what-the-views-share) hold, and the eleven dialects named there.

**What it builds on and what it changes.** The fields of [What the views share](#what-the-views-share), written by `Out` and `render` in the crate's `backplot.rs` and checked by `validateBackplot` in `src/lib/core/backplot/types.ts`. `backplot_compute` gets a switch for the times. `buildModel` (`model.ts`) sorts the moves into three groups today (rapid, feed, arc), and `draw` (`render.ts`) strokes one line style per group. A second order by colour class is added beside it. The points of the path are not built again, and picking and the caliper stay as they are. The counting of values and the choice of steps is a new pure module, `core/backplot/colour.ts`. The colours are CSS variables with a light and a dark set. The choice joins `BackplotControls` in `src/lib/app/backplot.ts`.

**Steps.**

1. Feed, speed and tool call per move in the crate, the contract, its fixtures (`tests/fixtures/backplot`), and the tests that the feed is the one Statistics and Time uses. S.
2. Colour by tool, feed and speed, with the legend, the click, the guide. Speed test with 300,000 lines. M.
3. The record of the times, the test against the Statistics and Time table, and colour by time. M.

**What it waits for.** The lanes *feeds* (which feed is in force) and *cycles* (the Backplot, Statistics and Time). Both change the code of step 1. It is the first of the views: 5k-02 to 5k-05 and 5i-07 use its fields. `colour.ts` can start now.

**Decisions for the owner.**

1. *What does the colour Time show?* Proposed: the moment in the program, from start to end. The other answer is the duration of each move. A long move is then always the brightest, and a slow feed already shows under *Feed*. The time per tool belongs to the time strip (5k-04).

**Recommendation.** Build it. It finds a wrong feed that no list shows as fast, and the other views need its first and third step in any case.

<a id="note-5k-02"></a>

### 5k-02 Path compare

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** Two versions of a program are drawn over each other in the Backplot. You start a [comparison](../user/README.md#comparing-two-programs) as today and press **Compare Paths** in its toolbar. The text compare stays in the middle, and the Backplot panel on the right shows both paths:

| Colour | Meaning |
|---|---|
| Grey | The same move in both programs |
| Red, wide and pale | Only in the old program |
| Green, thin, on top | Only in the new program |
| Blue | The same move, at another place in the program |
| Violet | The same move with another feed, speed or tool |

Changed moves are drawn last, so grey never hides them. The width tells red from green for those who do not see the difference. Each class can be switched off. A list below the plot has one row for each run of changed moves:

```
T3   old N410-N455   new N420-N465   12 moves removed, 12 added
T5   old N900-N980   new N910-N990   40 moves, feed 800 -> 600
```

A click on a row or a line goes to that place in the compare. Of the two blocks of a move (where it starts, and the one that makes it) it takes the first whose text differs. When neither differs, it goes to the block that makes the move and says: *The text of this block is the same. The cause is further up* (a `G91`, for example).

**How moves are matched.** By geometry only. The aligned diff of the text only helps the click.

- *Two moves are the same* when the kind (rapid, feed, direction of the arc), the start and the end agree, and for an arc also the middle point and the whole turns. "Agree" is a distance of at most 0.0005 mm or 0.00005 inch in each axis, measured between the two moves and never through rounded values. The centre of an arc is not compared, because `R` and `I J` give slightly different centres.
- Work offset, compensation side, rotary position and a written tool vector must agree too. The same `X Y Z` under `G54` and `G55` is not the same place on the machine: it is red and green, and the row says why.
- *The order counts.* The two lists of moves, one channel at a time, are compared as a line diff compares lines. A move left over on both sides is then looked up in the other program: found there, it is blue.

| Case | Result |
|---|---|
| Posted again: other block numbers, comments, four decimals for three | All grey. A line says *1,240 moves differ by up to 0.0004 mm and count as the same*. In a `G91` program the rounding adds up; from where it passes the limit the path is red and green, and the machine drifts too |
| The same pass at five Z levels, one level changed | Five different moves, because Z is part of the move. The changed level is red and green, also in the top view, where it lies over the others |
| A spring pass at the same Z taken out | Red over grey. Counting each line once would have shown no change |
| One pocket moved | The pocket and the rapids to and from it are red and green, the rest grey. gEdit does not say "moved by 5 mm" |
| Operations in another order | The longest part that kept its order is grey, the other operations are blue, the new rapids between them red and green |
| At the edge of rounding | `X12.3454` and `X12.3456` are the same, though they round to different thousandths. `X10.` and `X10.001` are a change |
| An arc posted as lines, or one line as two | Red and green on top of each other. The row says *1 arc removed, 24 lines added* |

**What it refuses or leaves alone.** It changes nothing in either program.

- A side the Backplot refuses: *The old program cannot be drawn: gEdit does not read the positions of Heidenhain DIN/ISO programs yet.* Two different dialects can be compared, each read with its own profile. So can mm and inch. When one side does not say its unit, it is refused.
- What is not drawn is not compared. A picture without a difference says: *No difference in the drawn path. 14 blocks of the old and 14 of the new program are not drawn and were not compared.* A move with an axis or a rotary position that is not known is drawn in a colour of its own, *not compared*, and never grey.
- A corner rounding or a chamfer (Klartext `RND R5`, `CHF 2`). The Backplot draws the sharp corner today and does not list the block as *not drawn*. A program where only the radius of an `RND` changed would then show no difference. The Backplot has to list these blocks (or draw them) before step 3 of this view, so that the sentence above counts them.
- A stretch with more than 2,000 differences and no unique move in it is not sorted out. It is red and green as a whole, and a note names the lines.
- Values of work offsets, dwells and M codes are not in the picture. The text compare shows them.
- A file that is not open as a document has no machine, as in the compare today. Where that leaves numbers without a value, the note says to open the file.

**What it builds on and what it changes.** `AppShell.svelte` puts the compare in the place of the editor (region `overlay`) and the Backplot in the region `right`, so both can be on show today. Ending the comparison brings the normal plot back. `backplot_compute` runs once per side; `src/lib/app/backplot.ts` gets a second side. The sides, their profiles and machines come from `src/lib/app/compare.ts`, and the click uses `goToLine` there. New fields per move in `backplot.rs`: work offset and compensation side, and the rotary position where a program turns an axis. New pure module `core/backplot/pathDiff.ts`: anchors as in `matchLines` (`core/compare/aligned.ts`), and between them the Myers search of `core/transforms/lineDiff.ts`, which must take a test for "equal" in place of equal texts. The colours use the classes of 5k-01.

**Steps.**

1. The new fields per move in the crate, with fixtures. S.
2. `pathDiff.ts`, with every case of the table as a test, and a speed test. M.
3. Both paths in the panel, legend, switches, notes, the button. M.
4. The list of differences and the click in both directions. S.

By the measured speed of the Backplot, two programs of 300,000 lines take 20 to 40 seconds to read. Above 20,000 lines on either side it runs only on **Update**.

**What it waits for.** 5k-01 (colour classes, feed and speed per move), and with it the lanes *feeds* and *cycles*; the lane *pos*, which changes the path tracker; and the listing of corner roundings and chamfers in the Backplot (lane *cycles*). Step 2 can start now on made-up data.

**Decisions for the owner.**

1. *May a difference of at most 0.0005 mm count as the same move?* Proposed: yes, fixed, and always counted on screen. The text compare has no tolerance and keeps none. Without it here, a program posted with four decimals for three is red and green nearly everywhere.
2. *Blue and violet beside your grey, red and green?* Proposed: yes. With three colours, operations in another order would look removed and added at the same spot, and a changed feed would be grey.

**Recommendation.** Build it, after 5k-01. It answers what the text compare cannot after a new post: which part of the path changed.

<a id="note-5k-03"></a>

### 5k-03 Operation cards

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** A panel **Operations** shows one card per tool: a small picture of that tool's path, the tool number and description, its time, its feed range, the number of blocks not drawn, and the lines of its calls.

```
N10 T1 M6 (FACE MILL D63)
...
N90 T5 M6 (DRILL D8.5)
```

```
T1  FACE MILL D63   Time 1:42.0   Feed 300-800   line 10
T5  DRILL D8.5      Time 0:38.5   Feed 180       line 90
                    1 block not drawn
```

- A click on a card shows only that tool's moves in the Backplot, opens the panel if it is closed, and puts the cursor on the first call. A second click, or **All tools**, shows everything again.
- A tool called three times has one card with three line numbers, as it has one row in Statistics and Time. A click on a number goes to that call.
- Each picture has the whole program's path in faint grey and the tool's path in colour, in the same view and scale on every card. You see where on the part the tool works. A mill is shown isometric, a lathe in 2D.
- Moves before the first tool call are on a card *No tool*.

**What it refuses or leaves alone.** It changes nothing in the program.

- A tool whose moves are all not drawn, for example a tap, has an empty picture: *Nothing of this tool is drawn.* The card stays.
- A tool written as a variable has its own card.
- Without the machine's data the card has no time and says which value is missing: *No time: the rapid rate of Z is not set for this machine.* With blocks not timed it says *at least*.
- The [limits of all views](#what-the-views-share) hold: one channel at a time, calls not followed, eleven dialects.

**What it builds on and what it changes.**

- The fields of [What the views share](#what-the-views-share): `seg.call`, `calls` and `times.rows`. The time on a card is the text of the tool's row, so it is the same as in Statistics and Time.
- The feed range and the description come from the [Tool list](../user/scripts.md#tool-list) (`tool_list.rs`), not from `seg.feed`. Segments hold no feeds of cycles that are not drawn, so a range made from them could be too narrow. Both use the same tool label (`script::tool_label`). Where no row matches, the card shows no feed. It needs the way to get a report without showing it, which [5i-06](#5i-06-tool-list-and-setup-sheet-through-an-html-template) adds.
- One new field: `notDrawn[].call`, so that a card can count its own blocks.
- `ModelOptions` in `core/backplot/model.ts` has a channel filter today. It gets a filter by tool call. The Backplot says *Only T5* with a button to show all.
- `app/backplot.ts` computes only while the Backplot panel is visible (`setVisible`). It learns to count several viewers, so the panel and the cards share one run. Above 20,000 lines **Update** applies to both.
- Pictures use `buildModel`, `fit` and `draw` on a small canvas. A card is drawn when it scrolls into view.
- New: a panel contribution.

**Steps.**

1. The tool filter in the Backplot and the shared computing. S.
2. The panel with the cards, pictures, calls, the click, the guide. Speed test with 60 tools and 300,000 lines. M.

Tests: two calls give one card; a tap gives an empty card with its count; a card's time equals the table's cell.

**What it waits for.** 5k-01, step 1 (the tool call per move) and step 3 (the times). The lanes *cycles* and *feeds* come before those. 5i-06, step 1, for the report data.

**Decisions for the owner.**

1. *Where are the cards?* Proposed: a panel on the left, in the same place as the program map, one of the two at a time. The other answer is a list under the plot inside the Backplot panel, which leaves both small.

**Recommendation.** Build it. It gives an overview by tool that neither the program map nor the plot gives today, mostly from parts that exist.

<a id="note-5k-04"></a>

### 5k-04 Time strip

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** A bar over the whole program. Its width is machining time, not lines. Each piece has the colour of its tool, the same colours as [5k-01](#5k-01-path-coloured-by-a-value). It sits at the bottom of the Backplot panel.

```
|T1 ....|T2 ............................|T5 ..|T1 .|
 0:00                                        12:40.0
```

- A click goes to the block that runs at that moment. A mark shows where the cursor block is.
- Under the pointer: the tool and the line.
- Under the strip: the total, the rows per tool from Statistics and Time, and the colour of each tool.
- Tool changes are dark pieces of their own. A long dwell is visible as part of its tool.
- A long drilling tool shows at once. The same program with a slow feed shows a wide piece at that place.

**What it refuses or leaves alone.** It changes nothing in the program.

- A block that is not timed has no width, because its time is not known. It has a small mark at its place, and the strip says *at least 12:40.0, 3 blocks not timed*. A click on that text lists the blocks with their reasons.
- So the strip can look complete when a long roughing cycle is missing. When there are blocks not timed, the text stands beside the total, not only in a tooltip.
- Without a rapid rate there is no strip: *No time: the rapid rate of Z is not set for this machine.* With no machine chosen it says that. Widths without rapid times would be wrong.
- Without a tool-change time the strip is drawn, each change is only a line, and the text says *without tool changes*.
- A subprogram call is not followed and a loop counts once, so the strip is not the run of the machine. Calls, jumps and loops are among the blocks not timed.
- A program with channels shows one channel at a time. With *All channels* chosen in the Backplot, the strip asks for one. Times of channels are not added up.
- The [limits of all views](#what-the-views-share) hold, and the eleven dialects.

**What it builds on and what it changes.**

- `times.blocks`, `times.rows`, `times.notTimed`, `times.missing` and `calls` from [What the views share](#what-the-views-share). Widths come from the seconds of the blocks. Every number you read is a text from `times.rows`. The strip adds nothing up to print it.
- New: a pure module `core/backplot/strip.ts` that turns blocks into pieces. With 300,000 blocks it joins blocks of the same tool into one piece per screen pixel. A piece narrower than a pixel is still drawn one pixel wide, and the click opens the first block there.
- New: a small Svelte component inside `BackplotPanel.svelte`. The click and the cursor mark work as the [link with the editor](../user/backplot.md#the-link-with-the-editor) does. The strip goes to the block that takes the time (`times.blocks.line`). A click in the plot goes to the block where a line starts. The guide says so.
- The channel is the one the Backplot shows (`channelOf` in `app/backplot.ts`).
- Above 20,000 lines the strip follows an edit after **Update**, like the plot.

**Steps.**

1. `strip.ts` with tests: the pieces cover the total; blocks not timed are marked; 300,000 blocks. S.
2. The strip in the panel with click, cursor mark, texts and the guide. S.

**What it waits for.** 5k-01, step 3 (the record of the times). That step waits for the lanes *cycles* and *feeds*.

**Decisions for the owner.**

1. *Where is the strip?* Proposed: at the bottom of the Backplot panel. It shares the panel's computing and takes no height from the editor. The other answer is a row over the editor. It is wider, and it needs its own switch and computing when the panel is closed.

**Recommendation.** Build it. The table of Statistics and Time gives a sum per tool, but not when in the program the time goes. The work is small once the times are recorded.

<a id="note-5k-05"></a>

### 5k-05 Setup sheet with a picture

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** The sheet of [5i-06](#5i-06-tool-list-and-setup-sheet-through-an-html-template), with three parts more: a picture of the path, the extents, and the time per tool. It is not a new command. **Print Tool Sheet** and **Export Tool Sheet as HTML** get the two choices **Picture and extents** and **Times**, and the view of the picture: *Isometric*, *Top*, *Front* or *Side*. A lathe program has the 2D view.

```
Program O1234   part.nc   2026-12-28   Fanuc mill   Machine: VMC 1
[ picture of the path ]   Not drawn: 2 blocks (lines 88, 140)
Extents, G54:  X 0.0 .. 120.0   Y 0.0 .. 80.0   Z -12.5 .. 50.0
Tool  Description     First call  Feed     Speed   Time
T1    FACE MILL D63   12          300-800  1200    1:42.0
T5    DRILL D8.5      88          180      2600    0:38.5
Total at least 2:31.0, 1 block not timed (line 140)
```

**What it refuses or leaves alone.** It changes nothing in the program.

- The sheet never fails because of the picture. A part that cannot be made is replaced by a sentence: *No picture: gEdit does not read the positions of Heidenhain DIN/ISO programs yet.* The tool list is still printed. The same holds for Fagor and for a Sinumerik program that switches to the ISO dialect.
- Under the picture: what is not drawn, with the number of blocks, the lines and the reasons. Also *path as programmed, radius compensation not applied*, and *work offsets lie over each other* when there are several.
- Extents are the rows of the [Extents](../user/scripts.md#extents) command, per work offset, with the count *not resolved*. On a lathe the column says X is a diameter. They are never taken from the picture.
- Without the machine's Motion data the time cells say *not known*, and the sheet names the missing value.
- Channels: one picture, one set of extents and one time table for each channel of the file. Times are not added up.
- Calls are not followed. The sheet says so when the program has a call.
- A program too long for the print view of 5i-06 gets the same refusal as there.

**What it builds on and what it changes.**

- 5i-06: `core/sheet/` and `app/toolSheet.ts`.
- The picture: `draw` in `core/backplot/render.ts` needs only the small `RenderContext` interface. It draws on a canvas that is not on screen, with the light colours and a white background, at about 1600 pixels wide. The canvas is written into the page as a PNG data address. The view is fitted to the whole path. Points, caliper and highlight are off. Rapids are drawn dashed.
- The plot is computed for the sheet, also when the Backplot panel is closed (`backplot_compute` through `app/backplot.ts`). A long program can take some seconds, and the status bar says so.
- Times: the text of `times.rows` from [What the views share](#what-the-views-share). No sum of its own.
- Extents: the built-in `extents`, run for its report.
- Own templates (5i-06, step 3) get `{{picture}}`, `{{#extents}}`, `{{time}}` and `{{notDrawn}}`. The notes under the picture are part of `{{picture}}`, so a template cannot drop them.

**Steps.**

1. The picture as an image from the plot data, with its notes, on the sheet. S.
2. Extents on the sheet. S.
3. Times, per tool and total, and the placeholders for own templates. S.

Tests: a refused dialect still gives a sheet with the sentence; the time cells equal the Statistics and Time table; every not drawn block is counted on the sheet. Step 1 also needs a print check in the real window on each system.

**What it waits for.** 5i-06, steps 1 and 2. Step 3 here needs 5k-01, step 3. The lanes *cycles* (Extents, Backplot) and *feeds* (Tool list) come first. Steps 1 and 2 do not need 5k-01.

**Decisions for the owner.**

1. *One picture or several?* Proposed: one, in the view you choose. The other answer is two fixed views (isometric and top). It costs a second page on many sheets.

**Recommendation.** Build it, after the sheet of 5i-06. A picture on the paper shows at the machine which part and which side the program is for.

<a id="note-5i-06"></a>

### 5i-06 Tool list and setup sheet through an HTML template

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** Two commands beside [Print](../user/editing.md#print-and-export-as-html): **Print Tool Sheet** and **Export Tool Sheet as HTML**. The input is the whole program. The output is a page to take to the machine: a head (program name, file, date, dialect, machine), the table of the [Tool list](../user/scripts.md#tool-list) with its feed and speed ranges, the notes of that run, and empty boxes to fill in by hand (material, clamping, zero point).

```
Program O1234   part.nc   2026-12-28   Fanuc mill   Machine: not set
Tool  Description        First call  Calls  Feed     Speed
T1    FACE MILL D63      12          1      300-800  1200
T5    DRILL D8.5         88          2      180      2600
```

**What it refuses or leaves alone.**

- The table is the Tool list's own result. gEdit reads nothing a second time. A value the list does not give stays empty.
- All notes of the list are printed, for example that a tool could not be named. A template cannot drop them: if it has no place for them, they are added at the end.
- A value gEdit does not know says so ("Machine: not set"). The program name is printed only when the file has exactly one program header.
- If the Tool list cannot run, there is no sheet, and its message is shown.
- The program is not changed. The sheet works in every dialect in which the Tool list works. The list needs no positions, so Heidenhain DIN/ISO is included.
- A file with channels has a channel column. Channels in other files are not read, and the sheet says so.

**What it builds on and what it changes.**

- Data: the built-in `tool_list` (`src-tauri/crates/gedit-nc/src/tool_list.rs`) returns `columns`, `rows` and `findings`. No change to the crate.
- `app/scripts.ts` (`ScriptService`) shows a report in the Results panel today. It needs one way to run a built-in command and get the report back without showing it.
- New: `core/sheet/` (fill a template) and `app/toolSheet.ts`. The NC template engine (`core/templates/engine.ts`) is not used: it has no repeated rows and does not escape for HTML.
- Output: the file dialog and `escapeHtml` of `app/print.ts`. The page view is new. `PrintView.svelte` draws rows of program text and, by its own rule, never takes HTML.

**Own templates (step 2).** A file `sheets/<name>.html` in the configuration folder. It is HTML with placeholders: `{{program}}`, `{{file}}`, `{{date}}`, `{{dialect}}`, `{{machine}}`, `{{notes}}`, and `{{#tools}} … {{/tools}}` around one table row with `{{tool}}`, `{{description}}`, `{{feed}}` and so on. Nothing else: no conditions, no sums. Every value is escaped. An unknown placeholder refuses the template and names it, so that a spelling error does not print an empty column.

A template is checked against a short list of allowed tags and attributes (headings, text, tables, style, pictures written into the file). A script, a frame, a form or a link to the internet refuses the whole file, with the line. The exported page also forbids scripts and loading from outside.

**Steps.**

1. The built-in sheet: run the Tool list, build the page, **Export Tool Sheet as HTML**. S.
2. **Print Tool Sheet**, with a check in the real window on each system that the page breaks well and the head of the table repeats. S.
3. Own templates: the folder, the placeholders, the allowed list, **New Sheet Template** (a copy of the built-in one), and export and import of the configuration. M.

Tests: an NC comment with `<script>` arrives as text; every note reaches the page; a refused template writes no file; the rows equal the rows of the Tool list.

**What it waits for.** The feeds lane (5b), which changes the Tool List and the feeds it reports. Step 3 also touches the app lane's configuration files. The setup sheet with a picture (5k-05) comes after this and adds the picture.

**Decisions for the owner.**

1. Build the fixed sheet first, and your own template as a later step? *Proposed: yes.* The other answer puts the template format in from the start, and 5k-05 waits longer.
2. Which boxes to fill in by hand belong on the built-in sheet? *Proposed: material, clamping, zero point, notes.* Another list is only other text on the page.

**Recommendation.** Build steps 1 and 2: a tool sheet on paper is daily work, and the data already exists. Build step 3 only if the fixed sheet does not fit your shop.

<a id="note-5i-07"></a>

### 5i-07 Chart of axis positions and feed over the program

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** As the roadmap names it: a line chart. Across is the program, up are X, Y, Z and the feed. A click goes to the line.

```
N40 G1 Z-2. F200.
N80 G1 Z-4.
N120 G1 Z-8.      <- expected Z-6.
```

A chart of Z over the lines shows the steps -2, -4, -8. One step is twice as deep.

What it would add, beside what is planned or exists:

| Question | Already answered by |
|---|---|
| Lowest and highest value of an axis | [Extents](../user/scripts.md#extents), with the line |
| A feed out of line | [5k-01](#5k-01-path-coloured-by-a-value): colour and legend, with the line |
| Where the time goes, order of tools | [5k-04](#5k-04-time-strip), and colour by time |
| Shape, a wrong depth | the [Backplot](../user/backplot.md), front view, with the caliper |
| Z in program order | not answered |

Only the last row is new. A wrong depth in the middle of the range can hide in the plot, when a later pass or another tool draws over it. The tool filter of [5k-03](#5k-03-operation-cards) takes away most of that. Passes of one tool at the same X and Y still cover each other in the front view. The chart would also not show turned axes (A, B, C): the Backplot data does not hold their values.

**What it refuses or leaves alone.** If built, it changes nothing. A value that is not known leaves a gap. No line is drawn across a gap. Roughing passes, calls and frames are gaps too, so on many lathe programs the chart would be mostly holes. It keeps the [limits of all views](#what-the-views-share).

**What it builds on and what it changes.** The smaller form is one line of Z (X on a lathe) in the [time strip](#5k-04-time-strip), on the same time scale: `seg.to` for the value, `times.blocks` for the place, gaps where either is not known. Feed is left out, because 5k-01 shows it. New would be a few functions in `core/backplot/strip.ts` and one more row in the strip's component. It needs no change in the crate. A large program needs the lowest and the highest value per screen pixel, so that one deep block is not lost. As part of the strip it needs the machine's Motion data: without times there is no strip.

A full chart with four lines, zoom and its own panel is much more work. It needs scales for feed per minute and per revolution, and it shows mostly what other views show.

**Steps.** Only for the smaller form.

1. The Z line in the time strip, with gaps, the click, tests that a single deep block stays visible among 300,000, and the guide. S.

**What it waits for.** 5k-04. Nothing is to be done if it is closed.

**Decisions for the owner.**

1. *Do you check depths by reading Z in program order?* Proposed: close the item, and look again after you have used the views. If the answer is yes, build the Z line in the time strip.

**Recommendation.** Close it. The coloured path, the time strip and Extents answer nearly all of it, and the one case left is narrow. If the owner misses it in daily work, the smaller form is a few days.
