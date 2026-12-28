# Control help: what gEdit covers

What the built-in help of each control covers, measured against the control manuals: which
functions have a **code entry** (the hover text, the inspector and Edit Cycle read it) and which
have a **template** (a form that writes the lines). Written 2026-12-25, after the control help
round that took the built-in templates from 50 to 111 and added 69 code entries. The Okuma
machining-centre dialect ([step D7.1](more-dialects.md#d71-okuma-osp-machining-centre)) was added
later, with a code database of 617 entries and 37 templates today. The Haas and Mazak EIA/ISO milling
dialects ([step D7.2](more-dialects.md#d72-haas-milling-and-mazak-eiaiso)) followed, and then
Brother ([step D7.3](more-dialects.md#d73-brother-and-hurco-nc)). Heidenhain DIN/ISO
([step D7.4](more-dialects.md#d74-heidenhain-diniso)) was added after it, in a first version, and Fagor CNC 8065/8070
milling ([step D7.7](more-dialects.md#d77-the-manuals-of-2026-12-26)), in a first version too.
[Step D7.6](more-dialects.md#d76-presets-and-small-profiles) added two channel presets and no code
entries. [Step D7.7](more-dialects.md#d77-the-manuals-of-2026-12-26) added Mazak in G-code series T,
for turning.

The source is the manuals knowledge base: about 1,300 control and machine manuals, German and
English, searched and read page by page. Nothing in gEdit is copied from a manual: code numbers,
parameter names, argument order and value ranges are facts, and every label, description and
sample value is our own. Every entry and template of this round names its manual and page on the
review pages ([templates](reviews/templates.md), [code data](reviews/code-data.md)) and is marked
"review pending" until someone reads it on a control.

## In short

| Control | Code entries | of them new | Cycles (with a form) | Templates before | Templates now |
|---|---|---|---|---|---|
| Fanuc machining centre | 204 | 45 | 15 (14) | 10 | 29 |
| Haas milling | 285 | 149 | 34 (32) | 0 | 35 of its own |
| Mazak EIA/ISO milling | 227 | 128 | 22 (21) | 0 | 38 of its own |
| Brother CNC-C00 milling | 325 | 276 | 43 (42) | 0 | 29 of its own |
| Fanuc lathe, system A | 194 | 10 | 19 (17) | 8 | 25 |
| Fanuc lathe, system B | 196 | 4 | 19 (17) | 2 of its own | 14 of its own |
| Mazak EIA/ISO, series T (turning) | 189 | 132 | 16 (15) | 0 | 19 of its own |
| Heidenhain Klartext | 210 | 56 | 95 (83) | 10 | 47 |
| Heidenhain DIN/ISO, first version | 423 | 423 | 172 (167) | 0 | 7 |
| Fagor CNC 8065/8070 milling, first version | 344 | 344 | 23 (14) | 0 | 8 |
| Okuma OSP lathe | 233 | 55 | 34 (29) | 8 | 29 |
| Okuma OSP machining centre | 617 | 617 | 39 (26) | 0 | 37 |
| Sinumerik, turning and milling | 376 | 20 | 45 (44) | 11, and 1 program start for milling | 41, and 1 |
| **Together** | | **2259** | | **50** | **359** |

"Cycles" are the code entries of the group `cycle` (and Okuma's LAP codes); "with a form" means
the entry lists its words, so Edit Cycle and the hover can explain each one. The lathe sets
inherit the mill set's codes, so their code counts include them (Haas, Mazak and Brother too: "of them
new" counts the entries of their own files, those that replace a Fanuc entry included); system B uses the system A
templates except the fourteen it writes differently.

How the round was done: one author per code file wrote the content from the manuals, a second
reader who had not written it read every new template and entry against the manual pages, and
the findings were applied. The readers found one template that would have left the rotary axes
tilted (Sinumerik swivel), one frame that the control would have refused (Okuma driven tools),
and four problems in templates that shipped with v1.2.0 (below). Nothing was tried on a control.

## Fanuc machining centre

Manuals read: 0i-F Plus (B-64694EN, B-64694EN-2), 0i-F (B-64604EN-2), 30i-B (B-64484EN,
B-64484EN-2), 30i-A (B-63944GE-2), and the 16i/18i/21i manuals for cross-checks.

| Family | Code entry | Template |
|---|---|---|
| Drilling `G81`, `G82`, `G83`, `G73` | yes | yes |
| Rigid tapping `G84`, left-hand `G74`, both with a peck depth `Q` | yes | yes (`G74` new) |
| Boring `G85`, `G86`, `G89`, fine boring `G76` | yes | yes (`G86`, `G89`, `G76` new) |
| Back boring `G87`, boring with manual retract `G88` | yes | `G87` (new); not `G88`, whose retract is made by hand |
| Work offsets `G54`–`G59`, `G54.1` | yes | in the program start |
| Work offset by program `G10 L2`, `G10 L20` | yes | yes (new) |
| Tool offsets by program `G10 L10`–`L13` | yes | yes (new) |
| Local zero point `G52` | yes | yes (new) |
| Rotation `G68`/`G69` | yes | yes (new) |
| Mirror `G51.1`/`G50.1` | yes | yes (new) |
| Scaling `G51`/`G50` | yes | no: a machine setting decides whether 1000 or 100000 is full size, and whether `P` or `I`, `J`, `K` count |
| Tilted working plane `G68.2` with `G53.1` | yes | yes (new; the angle form only) |
| Tool centre point control `G43.4` | yes | yes (new, 30i and 31i) |
| Tilted plane `G68.3`, `G68.4`, tool direction by vector `G43.5` | yes | no: hardly written by hand |
| Look-ahead `G5.1 Q1` | yes | yes (new) |
| Smoothing `G5.1`, `G8`; exact stop `G9`, `G61`–`G64` | yes (`G8` new) | no: single codes, the hover text is enough |
| Subprograms `M98`, `M99`, `M198` | yes | the call and the frame (new) |
| Macro calls `G65`–`G67`, interrupt macro `M96`/`M97` | yes (`M96`/`M97` new) | `G65` (new) |
| Skip `G31`, protected area `G22`/`G23`, set-up error `G54.4`, `G53.2`, `G4.1`, `G11` | yes (new) | no |
| Cylindrical interpolation `G7.1`, hole circle by polar command `G16` | yes | yes (new) |
| Polar interpolation `G12.1` | yes | no: a mill hardly uses it, and the 0i-F Plus milling control does not have it |
| Reference point check `G27`, tool measuring `G37`, moves with the offset `G45`–`G48`, positioning from one side `G60` | yes (new) | no: set-up functions or old programs, the hover text is enough |
| Curves `G2.1`–`G2.4`, tool square to the path `G41.1`, figure copy `G72.1`/`G72.2` | yes (new) | no: options, written by CAM or once per machine |
| Grinding `G75`, `G77`–`G79`, `G81.1`, `G160`/`G161`; gear box `G81.4`, `G81.5` | yes (new) | no: options of special machines |

Gaps: the slot by circling, `G12.4`/`G13.4`: the manual is there, but the page that shows its words
is a picture in the knowledge base (B-64484EN-2 p.36-38; roadmap 5h-40), so the commands go on
reporting it as unknown.

## Haas milling

Sources: the Haas VF series operating manual (96-0107, German, 2006), of which only pages 161
to 192 and 206 to 211 are text in the knowledge base, and the training booklet for machining
centres ([the syntax note](syntax/syntax-haas.md)). The dialect is a child of the Fanuc mill:
115 new entries, 33 replaced, 29 removed. Everything is review pending; nothing was tried on a
control or on real output. The lathes and the newer control generation are not covered.

Gaps:

- open reading work, the manual is there: pages 1 to 160 of the German VF manual are pictures and need
  text recognition (roadmap 5h-40). They should hold the words of `G35`, `G36`, `G37`, `G136`, `G141`, `G143` and
  `G153` (their help says what they do, which setting they read and which `M` code watches them) and the
  values of `G10 L`, so no template writes a work offset yet;
- waiting for a manual: a second source for every code below `G154`, which rests on the booklet alone.

Expand Drilling Cycles writes out `G73`, `G81` and `G85` only. That is a limit of the command and
no gap of the help.

## Mazak EIA/ISO milling

Sources: the programming manuals for Fusion 640M, Matrix, Matrix 2 and SmoothG
([the syntax note](syntax/syntax-mazak.md)). The dialect is a child of the Fanuc mill: 67 new
entries, 61 replaced, 26 removed. Everything is review pending; nothing was tried on a control
or on real output. Mazatrol and turning are not covered.

The involute `G2.2` and `G3.2` has entries since 2026-12-28 (SmoothG, by option) and no template: it
is rare, and only a CAM system writes its values.

Gaps:

- open reading work, the manual is there: the words of a cycle that only a figure explains (`D` of
  `G75` to `G79`, `I` and `K` of the boring cycles, `Q` of `G71.1` and `G72.1`; SmoothG p.251-268).
  Until then the text sends the reader to the figure (roadmap 5h-40);
- waiting for a manual: what `G10.1` and `G61.4` do; the builder's M codes, which stand in the
  machine's own papers.

Two points are no gaps of the help. The turning and multi-tasking codes (`G270` to `G294` and
others) are a decision: a program with them is for a machine that also turns, and reading it needs the
diameters and contour blocks of a turning dialect. Single entries would not give that. No cycle is
written out: that is a limit of Expand Drilling Cycles.

`G10.9` (diameter or radius input) and `G10.1` (command address off) have no entry on purpose. Both can
change how the positions behind them count, and no mark of gEdit can say it: Translate and Rotate refuse
a program with an unknown code, and with an entry they would change it without a word.

## Mazak EIA/ISO, G-code series T (turning)

Source: the EIA/ISO programming manual of the Matrix control, H740PB0031E ([the
paper](syntax/mazak-integrex.md)). The dialect is a child of the Fanuc lathe: 65 new entries, 67
replaced, 70 removed, 19 templates of its own. Everything is review pending; nothing was tried on a
control or on a real program.

`G43.4` and `G43.5` say since 2026-12-28 which words they take and what is an alarm under them.

The alarm list names `G49`, alone in its block, as their end (Matrix, alarm 974); the list of the turning
codes has no `G49`. So they stay marked as open: gEdit leaves the blocks behind them alone.

Gaps, waiting for a manual: the M code list of the machine; a page that says which of the two is right
about the end of `G43.4` and `G43.5`; what `G41.2`, `G42.2` and `G10.1` do here. No cycle is written out: that is a limit of
Expand Drilling Cycles and no gap of the help. The template for a
contour on a cylinder (`G7.1`) is not offered: the manual sets `G18` in milling mode in its example
(p.97) and gives an alarm for it in the chapter of the planes (p.73).

## Brother milling

Sources: the CNC-C00 programming manual of the S500X1 and S700X1 (English 2012, German 2014),
with the operation manuals and the older CNC-A00 and B00 papers for single points ([the syntax
note](syntax/syntax-brother.md)). The dialect is a child of the Fanuc mill: 204 new entries, 72
replaced, 79 removed, 29 templates of its own. Everything is review pending; nothing was tried on
a control or on output of a CAM system.

Macro calls set up as G or M codes are settings of one machine, so no entry of gEdit can name them;
[the user guide](../user/dialects.md#brother-check-these-by-hand) says what gEdit does with them and how to
describe one.

Gaps:

- waiting for a manual: the programming manual (NC language) of the CNC-C00 machines from 2015 on: how
  the values of `G54.2` are written from a program, and any function there for a tilted plane;
- open reading work, the manuals are there: the letter of the start angle of `G376`, on one page of the
  thread cycle paper whose format line is a picture (the entry stays marked as not verified); and the
  scanned manuals of the A00 and B00 controls, which need text recognition (roadmap 5h-40). The help covers these two
  controls only as far as the readable pages agree.

Three points of the older list are no gaps of the help: feeds in cycle words other than `F` are left
by the owner's decision, with a note; which cycles Expand Drilling Cycles writes out and that spirals
are not computed are limits of the commands.

## Fanuc lathe (G-code systems A and B)

Manuals read: 0i-F Plus lathe (B-64694EN-1) and common manual, 30i-B lathe (B-64484EN-1), 0i-F
lathe (B-64604EN-1), the connection and parameter manuals for rigid tapping and the cycle
parameters.

| Family | Code entry | Template |
|---|---|---|
| Roughing and finishing `G71`, `G72`, `G73`, `G70` | yes | yes (`G72`, `G73` new) |
| Grooving `G75`, face grooving or drilling `G74` | yes | yes (`G74` new) |
| Threading `G76`; pass by pass `G92` (system B: `G78`) | yes | yes (pass by pass new, both systems) |
| Single passes `G90`/`G94` (B: `G77`/`G79`) | yes | yes (new, both systems) |
| One threading pass `G32` (B: `G33`), with the start angle `Q` | yes | yes (new, both systems) |
| Thread with a changing lead `G34` | yes | no: rare |
| Drilling on the face `G83`, on the side `G87` | yes | yes (`G87` new, both systems) |
| Pecking with a fixed retract `G83.5`, `G83.6`, `G87.5`, `G87.6` | yes (new) | a choice in the two drilling templates (new) |
| Rigid tapping on the face `G84`, on the side `G88`, both with a peck depth `Q` | yes | yes (new, both systems) |
| Boring `G85`, `G89` | yes | yes (new, both systems) |
| Speed limit and modes `G50 S`, `G96`, `G97`, `G98`/`G99` (B: `G92 S`, `G94`/`G95`) | yes | in the tool start |
| Spindle speed check `G25`/`G26`, polygon turning `G50.2`/`G51.2`, `G28.2`, `G30.2` | yes (new) | no |
| Subprograms `M98`, `M99`, macro call `G65` | yes | the call, the frame and the macro call (new) |
| Polar interpolation `G12.1`, contour on a cylinder `G7.1` | yes | yes (new, both systems) |
| Tool measuring `G36`, `G37` (`G37.1`, `G37.2`) | yes (new) | no: it needs the sensor and parameters of the builder |
| Circular threading `G35`; `G36` as a thread by parameter 3405 | only the second meaning of `G36` | no: rare |
| Spindle indexing `G96.1`–`G96.4` | no | no: machines with a servo spindle only |

System B differs where a cycle code is renumbered or a position is read differently; the system
B set has its own version of every template where that matters (program start, tool start,
single passes, threading, drilling, tapping, boring, polar and cylindrical interpolation).

Left open on purpose: `G35` and `G96.1` to `G96.4` have no entry, so the commands go on refusing a
block with one of them as an unknown code. Nothing in the code data says "an arc that is a thread" or
"an angle of the spindle", and with an entry Extents would leave out the bulge of the arc, and
Translate and Mirror would take the angle without a word. The milling codes `G2.1`, `G3.1`, `G45` to
`G48`, `G160` and `G161` are in neither list of lathe codes (B-64694EN-1 p.27-30, B-64484EN p.68-71)
and are removed here. The figure copy `G72.1` and `G72.2` is there: only the G code lists of the
lathe manuals leave it out (B-64484EN p.71, B-64484EN-1 p.417, B-64694EN-1 p.368). `G27`, `G60` and
`G81.1` are lathe codes but stay unknown to the lathe: with the entry of the mill, Mirror for the
counter spindle would leave their positions without a note.

Waiting for a manual: whether a line with only a comment between two single passes (`G90`, `G94`)
runs the pass once more. No page says so (B-64694EN-1 p.51-52 names blocks without a position), so the
templates tell the reader to write nothing there.

## Heidenhain Klartext

Manuals read: TNC 640 cycles (892905-18, 2019) and Klartext programming (892903-18, 2019), TNC
620 cycles (2015), iTNC 530 cycles (2010, 2011) and Klartext programming (2008, 2010) for the
differences. The templates write the TNC 640 parameter sets; the form says which lines an older
control does not know (`Q439`, `Q512`, `Q208`/`Q395` of cycle 205, `Q367` of cycle 233, `Q437` of
cycle 256, `Q376` of cycle 257, and cycle 233 itself on an iTNC 530, where cycle 232 does the job).

| Family | In the manuals | Code entry | Template |
|---|---|---|---|
| Drilling | 200–205, 208, 240, 241 | all (204, 241 new) | 200, 201, 202, 203, 205, 208, 240 (201, 202, 205, 208 new) |
| Tapping | 206, 207, 209 | all | 206, 207, 209 (new) |
| Thread milling | 262–265, 267 | all (263–267 new) | 262 (new) |
| Pockets, slots, studs | 251–254, 256–258 | all | 251–254, 256, 257 (254, 256, 257 new) |
| Face milling | 232, 233; 230, 231 on the iTNC 530 | all (230, 231 new) | both (232 new) |
| Point patterns | 220, 221, 224, `PATTERN DEF` with `CYCL CALL PAT` | all | 220, 221, a row, rows and columns, a full circle, single points (the last four new) |
| Contour cycles | 14, 20–25, 270–276; 30 on the iTNC 530 | all but 270 (30, 271–276 new) | contour pocket with 14, 20, 22, 23, 24, and its contour (new) |
| Contour moves | `APPR`, `DEP`, `RND`, `CHF`, `CR` | all | one contour with all of them (new) |
| Cylinder surface | 27, 28, 29, 39 | all (new) | none |
| Coordinates | 7, 8, 10, 11, 19, 26, 247, `TRANS DATUM` | all | datum shift and its reset (new) |
| Tilting | the `PLANE` functions | all | `PLANE SPATIAL`, `PLANE RESET` (new) |
| Tool tip control | `M128`, `FUNCTION TCPM` | all | both, on and off (new) |
| Special cycles | 9, 12, 13, 18, 32, 225, 238, 239 | all but 238 and 239 | 9, 32 on and off, 225 (new) |
| Program parts | `LBL`, `CALL LBL`, `REP` | yes | subprogram, call, repeat (new) |
| Turning by interpolation | 291, 292 | both (292 new) | none |
| Turning, gear cutting | 8xx, 285–287 | 28 turning cycles and 285–287 (new) | none |
| Probing | `TCH PROBE` 0 to 9, 30 to 33, 4xx and newer | none (the DIN/ISO file has the words) | none |

Gaps, and why the entry is enough or missing. **No entry, because gEdit would become less careful:**
cycles 270 and 239 act where they stand and hold no position, so with an entry Translate, Rotate and
Mirror would pass them, though 270 says on which side of the contour the tool goes and 239 moves the
axes; cycles 800, 801 and 892 set the turning up, and 800 turns the coordinate system; cycle 238
runs a program of the machine builder, and Check Program would ask for a spindle it may not need.
Unknown to gEdit, they are refused or reported, which is right.

The **probing cycles** stay without an entry for the same reason, not for want of a manual: they run
where they are written, hold absolute positions, and some of them set the datum or turn the
coordinate system. Tried on 2026-12-28 with their words and every fitting mark: a selection behind
the block then loses the warning that something unknown stands above it, because no mark says that
the datum or the rotation comes from a measurement. What the crate would need stands in roadmap 5h-34.

**An entry without a template:** the cylinder surface cycles (the builder prepares the machine, and
the contour lies on the unrolled surface; no position of them is reviewed, so the transformations
refuse them), 271 to 276 (options, for a contour of your own), the turning and gear cycles (options
of mill-turn machines, a dozen parameters each), turning by interpolation with 291 and 292 (an option; 292 reads a contour
of its own with X as the radius), 13 (`M19` or `M20`, by machine), 18 (207 does it better), 204,
224, 258 and 263 to 267 (rare or special tools).

**Of the iTNC 530, not of the TNC 640** (670388-12 p. 261-268): cycles 30, 230 and 231 have an entry and no
template, because newer controls use cycle 232 instead. Cycle 30 has no form: it is written in
numbered sub-blocks. The transformations refuse all three. No gap of this control waits for a manual.

## Heidenhain DIN/ISO

Sources: the German DIN/ISO programming manuals of the TNC 426/430, iTNC 530, TNC 620 and
TNC 640, with the TNC 640 cycle and probing manuals ([the syntax
note](syntax/syntax-heidenhain-iso.md)). The dialect ships in a **first version**: gEdit reads
the program and not its positions. 423 entries and 106 addresses in a code file of its own, and 7
templates. 47 cycles are derived from the Klartext entries and checked against a page each;
every cycle of the manuals has its words but `G801` and `G1001`, which have none; 10 are
marked not verified. Everything is review pending; nothing was tried on a control or on a real
program.

The turning, dressing and grinding cycles (`G800` to `G1033`) have their words since 2026-12-28, from the
cycle manual of the TNC 640. Its table of all cycles (p.896-901) says which of them wait for a call and
which run where they are defined.

So have the probing cycles `G400` to `G485`, `G1410`, `G1411` and `G1420` and the camera cycles `G600` and
`G601`, 50 in all: from the same manual (p.615-894), with the measuring manual 340590-11 beside it. `G440`
stands only in the manuals of the iTNC 530, `G485` only in the measuring manual. The text of each says
what it does to the datum, the rotation, the tool table or the kinematics, which functions have to be off
before it, and which word decides when a datum becomes active.

The seven templates (`G200`, `G201`, `G203`, `G205` to `G208`) write one block on one line, the form
that a manual of the TNC 426/430 prints (p.164-180), with the words it prints. The text of each says
that a newer control was not confirmed. There is no program start and no template for a cycle with
words only a newer control has: no page shows how its file writes them.

Gaps:

- waiting for a manual or a real program: how a newer control writes a cycle definition over several
  lines in a file (so Edit Cycle only changes written values); anything for the TNC7;
- a question the manual leaves open: whether `G238` needs a call (p.423 says yes, the table on p.897
  no). For `G270` and `G271` the table marks a call too, but their own pages (p.289, p.315) say that
  they act from their definition, and the scheme on p.314 shows no call behind `G271`; gEdit goes by
  the pages, in both languages. The same table also swaps the pages of 291 and 292.

## Fagor CNC 8065/8070 milling

Sources: the CNC 8065 programming manual (Ref. 1309) and, for the 8070, the quick reference (Ref.
0706), the milling cycles manual (Ref. 0809), the error list (Ref. 0804) and the examples (Ref.
0402); [the syntax note](syntax/syntax-fagor.md), with the page of every entry in its section 12.
The dialect ships in a **first version**: gEdit reads the program and neither its positions nor its
speeds. 344 entries and 26 addresses in a code file of its own, and 8 templates. Everything is
review pending; nothing was tried on a control or on a real program.

The templates write `G81` to `G88` in the form the 8070 cycles manual prints (p.15-46): the position
with `F`, the cycle in a block of its own, `G80`. The text of each says that the words are not
confirmed for the 8065. There is no program start: no page shows a whole program as a CAM system
writes it.

Gaps:

- waiting for a manual: the cycles manual of the CNC 8065, for its own words of `G81` to `G88` and
  `G160` to `G165` and for any word of `G210`, `G211` and `G212`;
- open reading work, the manual is there: the lathe model, in the quick guide of the CNC 8070 (p.18-26).
  Its cycles give the same numbers another meaning, so it needs a dialect of its own (roadmap 5d-47).

Three points are no gaps of the help. The words of `#PROBE` depend on the number behind it, and the
profile reads the number as a word of its own, so its help explains them and Edit Cycle has no form.
The conversational cycles are no text in a program. `G180` to `G189` and `G380` to `G399` call
subroutines of the machine builder.

## Okuma OSP lathe

Manuals read: OSP-P300 programming manual (LG33-019-R22, 2020), OSP-P200 lathe programming manual
(LG33-013-R4, 2008), the special functions manual (LG32-164) and the alarm list for the limits.

| Family | Code entry | Template |
|---|---|---|
| Thread cycles along Z `G71`, on the face `G72` | yes | yes (`G72` new) |
| Fixed threading `G31`–`G35` | yes | `G33`/`G31` and `G32`, pass by pass (new); not `G34`/`G35`, whose lead changes in the cut |
| Grooving `G73`, face drilling `G74` | yes | yes (`G73` new) |
| Tapping with the turning spindle `G77`, `G78`, synchronized `G107`, `G108` | yes (the words of `G107`, `G108` new) | yes (new) |
| LAP along Z `G81`, `G85`, `G87` | yes | yes |
| LAP on the face `G82`; LAP copy `G86` | yes | yes (new; `G86` as a choice of the LAP template) |
| LAP thread `G88` | yes | no: special threads, the contour is another one each time |
| Driven-tool drilling `G181`, deep hole `G183` | yes | yes, on the face and from the side (new) |
| Driven-tool tapping `G184`, left-hand `G298` | yes (`G298` new) | `G184`, on the face and from the side (new) |
| Driven-tool synchronized tapping `G178`, `G179` | yes (words new, the deep-hole words `LD` and `LK` too) | yes, on the face and from the side (new) |
| Driven-tool boring and reaming `G182`, `G189` | yes | yes, on the face and from the side (new) |
| Driven-tool threads `G185`–`G188` | yes (words new) | `G185` (new); the others are rare |
| Keyways `G190`, with `M211`–`M214` | yes (words new) | yes, on the side and on the face (new) |
| Keyway along Y `G191`; fine and back boring `G296`, `G297` | yes (new, or words new) | no: a Y axis, or shifts that only the settings of the machine show |
| Subprograms `CALL`, `RTS`; modal call `MODIN`, `MODOUT` | yes | call and frame (new) |
| Waits, overrides, barriers and cycle options (M codes) | most (17 new) | not applicable |
| The blank for the graphic, `DEF WORK` to `END` | yes (new) | no |
| A tool changer: `M6`, `M228`, `M321`, `M323`, `M421`, `M423`, `G171`, `TLID`, `MT=`, `TL=`, `TD=` and others | yes | no |
| Words beside a tool call: `BA=`, `BT=`, `TP=`, `OF=`, `OS=`, `TDS=` | yes (new) | not applicable |
| Local shift and rotation `G11`/`G10`, repeated blocks `COPY`/`COPYE`, slant `G127`/`G126`, 3D conversion `G303`/`G302` | yes (new) | no: options, and a wrong copy moves everything behind it |
| B-axis mode `G149`/`G148`, tool offset turned with the B axis `G158`, `G159`/`G160`, tool centre point `G255`/`G254` | yes (new) | no: gEdit cannot place a position while the B axis turns the tool |
| Mirrored X `G105` | by name (new) | no |
| Machine macros `G172`–`G176`, `G205`–`G214` | no: named only, and a macro can leave a mode on | no |

Gaps: the commands go on reporting these codes as unknown, because an entry would let them pass
and no mark says what they do: `G62` (it mirrors nothing; it compares the program with a setting
of the machine), the torque codes `G22`, `G28` and `G29`, single block ignored `G304`/`G305`, the
constant surface speed of turret C `G310`, the W axis on turret C `G322`, the control of the cutting
point `G460`/`G461` and the count of the time left `G475`/`G476`. The same holds for `G104`, the end of the
mirrored X, so behind `G105` the positions are left alone to the end of the program, and for `G150`
and `G151`, which switch the C axis, the Y mode and the B-axis mode together (LG32-163-R10 p.376). Taper turning `G69`, `G70` waits for a look at the figures
(LG33-019-R22 p.288-293; roadmap 5h-40): only they show where the taper sits. Gear hobbing is
described in two forms, and gEdit knows neither: `M556 O… RC= RJ= CF= HA= MN= F` with `M555` (LG32-164-R8
p.288-292), and the cycle `G79`, a macro that switches the same mode on and off around one cut
(LG32-164-R30 p.262-267). `G79` has no entry because one would let its positions and its feed pass
without a line; those pages do not say whether the feed is per minute or per revolution. `G467`–`G469` and `G275`–`G287` are waiting for a
manual: only the list of 2014 names them (LG33-019-R6 p.438, p.442). `G444`/`G445` and
`G452`/`G453` stand in the list of 2020 (LG33-019-R22 p.524); `G445` has its words in LG32-164-R8
p.659 and works only under `G255`, which is refused already. After `G171
AHP=4` the positions are left alone although the Y mode is off: gEdit has no mark for a code whose
word decides.

## Okuma OSP machining centre

Manuals read: OSP-P200M programming manual MG33-018-R11 (German, 2011) and MG33-018-R1 (2005),
and the measuring manual MG61-012-R7 for the shape of measuring calls
([the syntax note](syntax/syntax-okuma-mc.md)). No OSP-P300M programming manual and no
special-functions manual is there. Everything is review pending and nothing was tried on a
control.

| Family | Code entry | Template |
|---|---|---|
| Drilling `G81`, `G82`, peck `G73`, deep hole `G83` | yes | `G81`, `G73`, `G83` (two forms) |
| Tapping `G84`, left-hand `G74` | yes | yes |
| Boring `G85`, `G89`, fine boring `G76` | yes | yes (`G89` as a choice, new) |
| Boring `G86`, back boring `G87` | yes | yes (new) |
| Return level `G71`, `M52`–`M54` | yes | `G71` |
| Synchronized, deep-hole and several-step cycles `G79`, `G88`, `G272`–`G274`, `G281`–`G284` | names only: waiting for a manual | no |
| Hole patterns `LAA`, `GRDX`/`GRDY`, `DGRDX`/`DGRDY`, `SQRX`/`SQRY`, `BHC`, `ARC`, `OMIT`, `RSTRT` | yes | `LAA`, `GRDX`, `BHC`, `DGRDX`/`DGRDY` (new) |
| Area milling `FMILR`, `FMILF`, `PMIL`, `PMILR`, `RMILO`, `RMILI` | yes | yes (pocket and rim new) |
| Chamfer and rounding `CHFC`, `CHFR` | names only: waiting for a manual | no |
| Work coordinates `G15`, `G16`, `G92`, shift `G11`, scaling `G51`, mirror `G62`, copy `COPY` | yes | `G15`, `G16 H0`, `G11` |
| Length, radius and 3D compensation `G53`–`G59`, `G40`–`G42`, `G43`/`G44` | yes | `G56`, `G53`, radius |
| Moves, arcs, helix, dwell, fixed positions `G30` | yes | yes |
| Subprograms `CALL`, `RTS`, `MODIN`, `MODOUT`, macro calls, jumps | yes | call, frame, `IF`, `MODIN` (new) |
| Macros of the machine builder `G300` to `G335`, `G338` to `G399` | yes, without the words: each builder defines them | no |
| Macros `G501` to `G580`, run once or after every move as the machine is set | yes, without the words: the manual only names them | no |
| Five-axis, high-speed control, turning on the mill | names only: waiting for a manual; four more by elimination, not verified (new) | no |
| M codes | 207 | not applicable |

Gaps, all waiting for a manual: the OSP-P300M programming manual or a manual of the special
functions of a machining centre. Neither is there, and the manuals we have only name these codes in
a table (MG33-018-R11 p.273-279):

- `CHFC`, `CHFR`: which word carries the size, and in which block the pair stands;
- `G79`, `G88`, `G272`–`G274`, `G281`–`G284`: the words. The lathe uses the same numbers for other
  functions, so its words are no help;
- the five-axis, high-speed and turning codes (`G45`–`G47`, `G68`/`G69`, `G130`–`G155`, `G159`,
  `G164`–`G189`, `G192`–`G197`, `G256`, `G260`–`G267`, `G296`/`G297`, `G336`/`G337`,
  `G414`–`G438`): the words, and what they do to the positions;
- the last rows of the table (p.277) are broken. `G445`, `G453`, `G467` and `G469` have an
  entry marked not verified, matched by elimination and by the clean lists of the lathe:
  LG33-019-R22 p.524 (`G444`/`G445`, `G452`/`G453`) and LG33-019-R6 p.442 (3D coordinates: `G467` index,
  `G468` off, `G469` on). Their end codes `G444`, `G452` and `G468`, and
  `G442`, `G443` and `G450`, have none: the commands go on reporting them. One look at the printed page 266 settles all ten (roadmap 5h-40).

## Sinumerik (turning and milling)

Manuals read: 840D sl NC Programming (SW 4.94, 2020, and SW 4.92, 2019), the 840D sl/828D
manuals Arbeitsvorbereitung, Turning and Milling (2013), and a 2004 cycles manual for the older
840D signatures. The 840D cycles manuals of 2006 and 2008 are in the knowledge base without readable
text, so the older signatures could not be compared with them.

| Family | Code entry | Template |
|---|---|---|
| Drilling `CYCLE81`, `82`, `83` | yes | yes |
| Reaming `CYCLE85`, boring `CYCLE86` | yes | yes (new) |
| Boring `CYCLE87`–`89` | yes | `CYCLE89` (new); `CYCLE87` and `88` stop the program at every depth, and the current manual no longer lists them |
| Tapping `CYCLE84`, with a compensating chuck `CYCLE840` | yes | yes (`CYCLE840` new) |
| Hole patterns `HOLES1`, `HOLES2`, grid `CYCLE801` | yes (new) | yes (new) |
| Pockets `POCKET3`, `POCKET4` | yes | yes (new) |
| Face milling `CYCLE61`, older `CYCLE71` | yes (`CYCLE71` new) | `CYCLE61` (new) |
| Slots `SLOT1`, `SLOT2`, `LONGHOLE` | yes (`LONGHOLE` new) | yes (new) |
| Spigots and polygon `CYCLE76`, `77`, `79` | yes (new) | yes (new) |
| Thread milling `CYCLE70`, `78`, older `CYCLE90` | yes (new) | `CYCLE70` (new) |
| Path milling `CYCLE72`, contour call `CYCLE62` | yes (words of `CYCLE62` new) | yes (new) |
| Engraving `CYCLE60`, contour pocket `CYCLE63` with predrilling `CYCLE64`, open slot `CYCLE899` | yes (new) | yes (new) |
| Swivel `CYCLE800`; frames `TRANS`, `ROT`, `AROT` | yes | yes (new) |
| Stock removal `CYCLE95`, `951`, `952` | yes | yes (`951`, `952` new) |
| Grooving `CYCLE93`, `CYCLE930` | yes | yes (new) |
| Parting off `CYCLE92` | yes | yes (new) |
| Thread turning `CYCLE99`, older `CYCLE97`, thread chain `CYCLE98` | yes (words of `98` new) | `CYCLE99`, `CYCLE97` (new) |
| Undercuts `CYCLE94`, `CYCLE96`, `CYCLE940` | yes (`94`, `96` and the words of `940` new) | no |
| Corner behaviour `G450`/`G451`, contour allowance `OFFN` | yes (new) | not applicable |

The templates write the argument lists of the current controls (SINUMERIK Operate, 840D sl).
Where an older 840D has another cycle for the job, the template description says so
(`CYCLE93`/`CYCLE930`, `CYCLE97`/`CYCLE99`, `CYCLE61`/`CYCLE71`).

Waiting for a manual: a template for `CYCLE78`, which drills and mills a thread with one tool. No
page here says which digit of `_FFA` means which unit of feed.

`CYCLE63` also mills what a larger cutter left in a pocket, and spigots: the entry explains the digits,
the template writes the pocket only. The `CYCLE60` template writes text on a straight line; text on an arc
and mirror writing are in the entry. No manual here says where the tool stands in X and Y behind these
four cycles, so Rotate and Translate refuse a selection that starts behind one of them.

The entry is enough: for `CYCLE98` and `CYCLE940`, because a chain of threads has too many arguments
for a form that would be easier than the one of the control, and the manuals show the four sides of
an undercut only in a small drawing. `CYCLE87`, `CYCLE88`, `CYCLE94`, `CYCLE96`, `CYCLE71` and
`CYCLE90` belong to older controls. The `CYCLE952` template cuts from a bar: grooving, plunge turning
and rest material are not in it.

## Found in content that shipped with v1.2.0

The second readers also read the templates around the new ones. Fixed in this round:

- **Fanuc lathe, system B, face drilling:** `G83 Z… R…` was written under `G90`. The manuals
  contradict each other on whether `R` is then a distance or an absolute position; read as
  absolute, the tool would go at rapid into the part. System B now has its own version, written
  under `G91`, which is right under both readings.
- **Fanuc lathe, face drilling:** the sample values put the R point on the face itself.
- **Okuma driven-tool drilling:** the turning spindle was not stopped and the C axis not
  released before `M110`; the control refuses that.
- **Sinumerik thread turning (`CYCLE99`):** the sample cut towards the chuck with `M4`, which
  is a left-hand thread.
- Wrong or incomplete texts: Klartext cycle 262 `Q355`, Okuma `G183` `L`, Okuma `G190`, the
  Okuma thread pattern left unwritten, the missing arguments of `CYCLE92` and `CYCLE930`.

Left open by this round and answered on 2026-12-25: Renumber and Remove Block Numbers did rewrite
the `N` words between `G10 L50`/`L52` and `G11`, where `N` is a parameter number and not a block
number. They leave these lines alone now (`syntax.blockNumber.dataEntry` of the Fanuc profiles).
The values are `L3`, `L25`, `L50`, `L52`, `L75`, `L76` and `L77`, and `L30`, which only the manual
of the 16i/18i punch press control has. What still reads such a line as an ordinary block is in
[the roadmap, 5c](roadmap.md#5c-cycles-reports-checks-and-the-backplot).

## Controls in the knowledge base that gEdit has no profile for

The knowledge base holds programming manuals for more controls than gEdit reads. None of this is
built; it is what a next round could start from. The finish plan parks several of these as
"waiting on a manual" ([part D5](archive/v1.2-finish.md#d-after-v120)); for those the manual is now there.

Checked on 2026-12-25 by listing the manuals of every manufacturer in the knowledge base and
reading sample pages for the syntax. The manuals were not read through: each row says that
there is enough to start from, not that the manual answers every question.

**A dialect of its own, or a child of a shipped one.** Full programming manuals are there.

| Control | Manuals there | What it would give |
|---|---|---|
| Hurco WinMax and Ultimax NC | NC programming manuals for Ultimax 4 (159 p.) and WinMax (204 to 278 p., German and English), and the owner's post-processor notes | **Parked** ([step D7.3](more-dialects.md#d73-brother-and-hurco-nc), [syntax note](syntax/syntax-hurco.md)). Two text formats, not the conversational screens: ISNC (optional, close to Fanuc) has a written code file that needs core changes before it can be registered; BNC (standard) is another language, and the Ultimax 4 manual covers only BNC. No manual newer than 2011 and none for ISNC on an Ultimax 4 |
| Philips MillPlus IT | Programming manuals for V410–V500 (709 p.), V520 (650 p.) and V600 (537 p.) | A dialect of its own for the older milling machines that carry it: a cycle is defined and then called with `G79` (V520, p. 192) |
| Sinumerik ISO dialect | ISO milling (2009, 2012) and ISO turning (2012) manuals for 840D sl / 828D | Fanuc-style programs on a Sinumerik; `G290` and `G291` switch between the two languages (ISO milling, p. 7). Done in [step D7.6](more-dialects.md#d76-presets-and-small-profiles): a program whose first block is `G291` and that has no `G290` opens with a Fanuc profile; any other program with one of the two is Sinumerik, and commands that would read its ISO part wrongly refuse |

**A bigger step.** The manuals are there, but the language needs more than a code list.

| Control | Manuals there | What it would give |
|---|---|---|
| Traub TX8i | TNL 18 programming manual (2011, 468 p.), TNX 65 basics | A dialect of its own (parked in D5): `$1`, `$2`, `$3` name the channels and `!` marks the waits. Not a preset on the Fanuc lathe: common codes mean something else, and no page shows how the channels stand in a file ([D7.6](more-dialects.md#d76-presets-and-small-profiles)) |
| Citizen Cincom | A programming manual (524 p.) and a programming training paper for the M432, two operating manuals | A dialect for sliding-head lathes (parked in D5), with `$1`/`$2`/`$3` sections and `!` wait marks (training paper, p. 19). The programming chapters of the 524-page manual have no readable text. No preset (the owner's decision, 2026-12-26, [D7.6](more-dialects.md#d76-presets-and-small-profiles)); the user guide gives the channel patterns |
| Heidenhain CNC PILOT 4290 (DIN PLUS) | User manual (729 p.), training paper (294 p.), B and Y axis programming (117 p.) | A turning language built from section keywords such as `PROGRAMMKOPF`, `REVOLVER`, `BEARBEITUNG` and `ENDE` (user manual, p. 135). No programming manual proper |
| Bosch Rexroth IndraMotion MTX | Programming manual (696 p.) | A dialect of its own; rare as CAM output |

**Machine presets on a shipped profile.** No new language: the builder's manuals add M codes
and cycles to a control gEdit already reads. Builder-specific cycles and wait-code sets are
[not planned](roadmap.md#not-planned), so these are presets at most.

| Control | Manuals there | What it would give |
|---|---|---|
| WFL Millturn (Sinumerik) | The Millturn programming chapters, the auxiliary function list, programming examples | A channel preset for the wait cycle `SYNC(n)` ([D7.6](more-dialects.md#d76-presets-and-small-profiles)). No machine preset: the tool change `TLCH1` switches `X1` between diameter and radius, which no setting describes |
| Index C200, G200, G220, R200 (Sinumerik) | Programming notes and manual-programming manuals | Nothing of its own: the archive preset of the Sinumerik profile reads the program names of these machines, the short ones since D7.6 |
| DMG MORI CTX, GMX, NTX, SPRINT (Sinumerik) | Programming manuals for 840D and 840D sl, an M function list | A channel preset for structure programs (D7.6), from the training books. No machine preset: the builder's settings are the defaults of the profile |
| Nakamura-Tome, Doosan Puma MX, Biglia, Hwacheon, Monforts (Fanuc) | Their programming manuals for Fanuc lathe controls | Presets on the Fanuc lathe profile |

**Thin: part of what a profile needs.** Each was read into on 2026-12-25; the last column says
what the manuals carry and what is missing. A control is also named here so nobody searches twice.

| Control | Manuals there | What they carry, and what is missing |
|---|---|---|
| Selca S3000/S4000 | A function reference (68 p.) | Every G function with its words, for example `G48` for tool length compensation (p. 10–11) and `G81` with its `D8=` to `D11=` words (p. 19–20): enough for code help. Missing: the program structure (header, comments, subprogram files), so no profile |
| Star SV-20 | The G table (4 p.), the M tables of both heads (12 p. each), a tool page | A Fanuc-style lathe with Star's own codes, such as the plane selections `G150`, `G154` and `G158`. Lists only, and the scan reads badly, so every code needs checking on the page. A preset on the Fanuc lathe profile at most |
| Deckel Dialog 4 | A programming course (56 p.) | The G functions, the addresses and the cycles as a course lists them (p. 41–56). An old control with meanings of its own: `G17` is length compensation in +Z (p. 55). Missing: a reference manual |
| Mitsubishi M700V | One booklet on inclined-surface machining (55 p.) | `G68.2`, `G68.3`, `G53.1` and `G53.6` (p. 17–18) and nothing else. Missing: the programming manual |
| Okuma OSP-P300 machining centre | None; the OSP-P300 manuals are for lathes and multitasking machines | Waits for a manual |

**Out of scope.** Conversational screens and what they store ([not planned](roadmap.md#not-planned)):
Fanuc Manual Guide i, Mazatrol, the Hurco and Brother conversational programs, ShopTurn and
Okuma's IGF. Their manuals are in the knowledge base and are not a source for gEdit.

## Keeping this page right

The counts in the first table come from the code files (`src/lib/data/codes/*.json`, as the app
resolves them in `tests/fixtures/resolved/codes/`). When templates or entries are added, update
the table and the family rows of that control. A family goes from "no" to "yes" only with a
manual page behind it.
