# Dialects

Every control reads NC code a little differently. A comment is `( ... )` on one and `;` on
another; one numbers every block and refuses a program that does not; `X10.` and `X10` are
the same value on one control and a factor of a thousand apart on the next.

gEdit keeps all of that in a **dialect profile** — one data file per control family. The
editor itself has no favourite dialect: highlighting, the program map, the cleanups, the
renumbering, the code help and the scripts all ask the profile.

A profile says how a program is **written**. How one particular control **reads** it — what
`X50` is worth, which G-code system a lathe is set to, whether `X` is a diameter when the
program starts — is a separate thing, and it lives in a
[machine configuration](machines.md). The profiles that ship are not the only ones: you can
write [profiles and code files of your own](profiles.md), which start from one of them and
change only what differs.

## In brief

- Thirteen dialects ship: Fanuc mill, Haas milling, Mazak EIA/ISO milling, Brother milling, Fanuc lathe, Mazak EIA/ISO turning (G-code series T), Heidenhain Klartext, Heidenhain DIN/ISO, Fagor CNC 8065/8070 milling, Okuma OSP lathe, Okuma OSP machining centre, Sinumerik 840D turning and milling. The status bar shows which one a program has.
- gEdit picks the dialect from the file extension and the content (the first 400 non-empty lines). Content beats extension. A dialect you pick by hand is remembered for that file.
- A **Haas**, **Mazak** or **Brother** program opens with its own dialect only when it has a code or a form of a block that only that control writes. Otherwise it opens as **Fanuc**: set the dialect by hand or through the machine.
- **Mazak turning** (Integrex IV) has [a dialect of its own](#the-mazak-series-t-turning-profile), a first version. A plain turning program opens as the Fanuc lathe: set it by hand. Never read such a program as *Mazak EIA/ISO milling*.
- **Heidenhain DIN/ISO** is a first version: gEdit reads the program, but refuses every command that changes or computes positions ([details](#heidenhain-diniso)).
- **Fagor CNC 8065/8070, milling** is a first version too: it refuses the commands that change or compute positions, feeds or speeds. A plain program opens as Fanuc or Sinumerik: set the dialect by hand ([details](#fagor-cnc-8065-and-8070)).
- An Okuma machining-centre program opens with its own dialect, **Okuma M**, when it shows a milling mark such as `G56 H…`. Without one it opens as the lathe: set the dialect by hand. A control with no profile is read by the closest dialect.
- Changing the dialect changes nothing in the text. If the status bar shows the wrong one, click it and choose.
- The code help is written for the subset CAM systems emit. Your control's manual is the authority.

| On this page | |
|---|---|
| [What ships](#what-ships), [Which dialect a file gets](#which-dialect-a-file-gets), [When gEdit is not sure](#when-gedit-is-not-sure) | The thirteen profiles and how one is chosen |
| [What a profile decides](#what-a-profile-decides) | Comments, block numbers, tool changes, program start and end |
| [Haas](#the-haas-milling-profile), [Mazak](#the-mazak-eiaiso-milling-profile), [Brother](#the-brother-milling-profile), [The Fanuc lathe](#the-fanuc-iso-lathe-profile), [Mazak turning](#the-mazak-series-t-turning-profile), [Heidenhain DIN/ISO](#heidenhain-diniso), [Fagor](#fagor-cnc-8065-and-8070), [Okuma lathe](#the-okuma-osp-lathe-profile), [Okuma machining centre](#the-okuma-osp-machining-centre-profile), [Sinumerik turning](#the-sinumerik-840d-turning-profile), [Sinumerik milling](#milling-on-sinumerik) | What is special to each |
| [Names, texts and keywords](#names-texts-and-keywords-that-are-read-as-such), [Codes added from the control manuals](#codes-added-from-the-control-manuals) | What the code help covers |
| [What the checks and the arithmetic read](#what-the-checks-and-the-arithmetic-read-from-a-dialect), [Other controls](#other-controls), [Writing your own profile](#writing-your-own-profile) | The rest |

## What ships

| Profile | Status bar | For |
|---|---|---|
| **Fanuc (ISO) mill** | `Fanuc` | ISO/G-code programs for milling machines and machining centres — Fanuc and the many controls that emit the same code |
| **Haas milling** | `Haas` | Milling programs for Haas controls of the 2006 generation |
| **Mazak EIA/ISO milling** | `Mazak` | EIA/ISO milling programs for Mazak controls (G-code series M), not Mazatrol conversational programs |
| **Brother CNC-C00 milling** | `Brother` | Milling programs for Brother machining centres with the CNC-C00 control |
| **Fanuc (ISO) lathe** | `Fanuc T` | Turning programs for Fanuc-style lathe controls, in G-code system A or B |
| **Mazak EIA/ISO, G-code series T (turning)** | `Mazak T` | EIA/ISO turning programs for the Mazak Integrex IV with the Matrix control. A first version: see [Mazak series T](#the-mazak-series-t-turning-profile) |
| **Heidenhain Klartext** | `Heidenhain` | Klartext conversational programs (`BEGIN PGM` … `END PGM`) |
| **Heidenhain DIN/ISO** | `TNC DIN/ISO` | The G-code language of the Heidenhain TNC milling controls (`.I` files). A first version: see [Heidenhain DIN/ISO](#heidenhain-diniso) |
| **Fagor CNC 8065/8070, milling** | `Fagor` | Milling programs in the text language of the Fagor CNC 8065 and 8070. A first version: see [Fagor](#fagor-cnc-8065-and-8070) |
| **Okuma OSP lathe** | `Okuma` | Turning programs for Okuma OSP lathe controls of the OSP-P200L kind: one or two turrets, the C axis and driven tools |
| **Okuma OSP machining centre** | `Okuma M` | Milling programs for Okuma OSP machining-centre controls of the OSP-P200M kind |
| **Sinumerik 840D (turning)** | `Sinumerik` | Turning programs for Siemens Sinumerik 840D controls, written in the control's own language |
| **Sinumerik 840D (milling)** | `Sinumerik M` | Milling programs for Siemens Sinumerik 840D controls, in the same language: a tool change is `M6`, and a `T` alone only preselects the next tool |

Haas, Mazak and Brother are **children of the Fanuc mill**: everything that holds for Fanuc
holds for them unless their own sections say otherwise ([Haas](#the-haas-milling-profile),
[Mazak](#the-mazak-eiaiso-milling-profile), [Brother](#the-brother-milling-profile)). In the same
way *Mazak EIA/ISO, G-code series T* is a child of the Fanuc lathe
([its section](#the-mazak-series-t-turning-profile)). The two Mazak dialects are not versions of one
another: many numbers mean something else in each.

Okuma has two profiles that share the language, one for turning and one for the machining
centre. The same numbers mean different things on the two, so the code help is separate:
[The Okuma OSP machining centre profile](#the-okuma-osp-machining-centre-profile) says what the
milling one decides, and [Which dialect a file gets](#which-dialect-a-file-gets) how a program
is sent to the right one. Siemens has two profiles that share one language too, one for turning
and one for milling; see [Milling on Sinumerik](#milling-on-sinumerik).

A Siemens control can also be switched to read Fanuc-style ISO code. A program written for
that mode is Fanuc code: read it with a Fanuc profile. gEdit cannot always tell; what opens how,
and what to set, is under [Sinumerik in ISO mode](#sinumerik-in-iso-mode).

## Which dialect a file gets

A dialect you picked by hand for a file wins: gEdit remembers it for that file
([Coming back where you left off](README.md#coming-back-where-you-left-off)). That holds for
a [profile of your own](profiles.md) as much as for a shipped one: it is in the list when you
click the dialect, and the choice is remembered for the file. Otherwise it scores each
profile:

1. The **extension** counts. `.nc` and `.tap` point at Fanuc, and `.cnc`, `.eia` and `.iso`
   a little less; `.h` points strongly at Klartext; `.i` points at Heidenhain DIN/ISO;
   `.mpf` and `.spf` point at Sinumerik.
   `.min`, `.sub` and `.ssb` point at Okuma more than any single line does — but not more
   than clear content of another dialect (see below). Any other extension, `.txt` included,
   counts for nothing.
2. The **content** of the first 400 non-empty lines counts:
   - a leading `%`, an `O1234` program number (or a `:1234` that stands alone on its line) or a
     line of `G`/`M` codes points at Fanuc. A line such as `:20 G1 X10 F100` is not a Fanuc
     program number: on Siemens it is a main block;
   - a numbered first block that opens with `BEGIN PGM` decides for Klartext on its own,
     like the two headers below; every other numbered Klartext block (`LN` included),
     `TOOL CALL` or `FMAX` points at Klartext, more weakly;
   - a first line `%NAME G71 *` (`G70` for inch), or the last block with that text behind its
     number (`N99999999 %NAME G71 *`), decides for Heidenhain DIN/ISO on its own. Short of
     that, a label `G98 L4`, a Q-parameter function such as `D01 Q9 P01 …`, a cycle with `Q`
     words, a tool call such as `T4 G17 S…` and blocks that end in `*` point at it;
   - a flow word such as `$IF` or `$GOTO`, a `#` statement with a name such as `#MSG` or `#CS ON`, a
     `%L NAME` header, a variable such as `V.P.DEPTH`, `G159=7` or `M3.S1` points at Fagor more than
     hundreds of ordinary lines point elsewhere. Nothing else does;
   - a `%_N_NAME_MPF` header (also when it is written as a comment, `;%_N_NAME_MPF`) or a `;$PATH=` line decides for Sinumerik on its own, and so does a
     tape start such as `%MPF100` or `%SPF234` of the older Siemens controls. `%MPF100 G71` is
     such a line too; with the star of its block, `%MPF100 G71 *`, it is the first line of a
     Heidenhain DIN/ISO program named `MPF100`. Short of
     that, a cycle call such as `CYCLE83(…)`, `T="…"`, `LIMS=`, `DIAMON`, `MSG(…)`, and —
     counting even on a line that moves `Y`, so a milling program is not outscored by its own
     ordinary moves — `=AC(`/`=IC(`/`=DC(`/`=ACP(`/`=ACN(`, `CR=`,
     `TRAORI`/`TRAFOOF`/`TRACYL`/`TRANSMIT`/`ORIWKS`/`ORIAXES`/`MCALL`/`SUPA`,
     `WORKPIECE(` and a bare `CYCLEnnn` point at Sinumerik. A short `%NAME_MPF` header starts
     the program for the map and the cleanups but does not decide the dialect on its own;
   - a `$NAME.MIN%` header decides for Okuma on its own, and so does a `G15 H…`/`G16 H…` or
     a `G56 H…` line without `G43`/`G44` on it — codes no Fanuc post writes, which is how an
     Okuma machining-centre program is told from a Fanuc one even without a header. Short of
     those, `CALL O…` or `MODIN O…`, `RTS` or `MODOUT`, a LAP call such as `G85 NLAP1`, a
     `G71`/`G72` with an `X` or `Z` end point and no `P` (a Fanuc `G71`/`G72` always carries
     `P`/`Q` or `U…R`), a `G77`/`G78` tap with `K`, or a line that continues its block with
     `$` and the words straight behind it (`$G84 …`) each count as much as a hundred ordinary
     lines. A `$` with a blank behind it counts for much less, because other controls write
     `$` comments (`$ ROUGH TURNING`) and must not be taken for Okuma. Further, `SB=`, `V1 =`, `IF […] N…`, a six-digit `T` word, a
     sequence name such as `NLAP1` and every numbered block (`N10 …`, a little, as on Fanuc)
     point at Okuma. A `G180`–`G189` driven-tool cycle is only a hint, not a strong
     marker: a Fanuc lathe's own builder macros can use the same numbers.

   Each line counts once, for the strongest thing it matched.
3. The highest total wins. A file that matched nothing at all — an empty file, an unknown
   extension, a plain text note — opens with the dialect of the document you were working
   in, or, with no document open, with the default dialect from
   `Settings ▸ Files ▸ Default dialect`.
4. **`G291` and `G290`**, alone in a block, switch a Siemens control to Fanuc-style code and back.
   gEdit looks for them in the whole program when Fanuc or Sinumerik has won. A program whose first
   block is the `G291` and that holds no `G290` opens as Fanuc (mill, lathe, Haas, Mazak or
   Brother, whichever has the highest total); any other program with one of the two opens as
   Sinumerik. Comments, `%` and a program number may stand above the first block. See
   [Sinumerik in ISO mode](#sinumerik-in-iso-mode).

**A profile of your own is picked automatically only through rules it added itself**: a
folder it lists (every program inside it, subfolders included, is read with the profile), an
extension of its own, or content patterns of its own. What it merely inherits from the
profile it starts from does not make it a candidate, and when it and a shipped profile
score the same, the shipped one wins, whatever the priority. So a profile of yours that only changes the numbering does
not take over the programs of the profile it starts from; pick it by hand, or give it a
folder. The details, with an example, are in [When your profile is
used](profiles.md#when-your-profile-is-used).

The extension is a **hint, not a verdict**. A Klartext program that somebody saved as
`part.nc` is still recognised as Klartext, because its content says so. A Fanuc-style
program saved as `.MPF` usually opens as Fanuc too, when it has a `%` line or an `O` program
number; without them the extension can win — check the status bar.

**The Okuma extensions are not a verdict either.** Line for line, an
Okuma turning program is Fanuc lathe code: `G00 X600 Z400`, `G96 S180 M03` and `G50 S2500`
read the same on both controls. What tells them apart is a handful of words that many
programs never use. And mistaking one for the other is not harmless: an Okuma `G71` cuts a
thread and its `F` is the lead, a Fanuc `G71` roughs a contour and its `F` is a feed — read
the wrong way, a feed script would change the pitch of the thread. A `.MIN`, `.SUB` or
`.SSB` file weighs in Okuma's favour more than any one ordinary line can, but clear
Fanuc content outweighs it:

- **A Fanuc program named `.MIN` opens as Fanuc**, when its content says so (a `G74`
  mill tap, a lathe roughing cycle with `P`/`Q`). A very short `.MIN` file with little
  content of its own may still open as Okuma — check the status bar, and set the dialect by
  hand once per file if your shop names Fanuc programs this way; gEdit remembers the choice.
- **An Okuma program under another extension** — `.nc`, `.txt` or none at all — is judged
  on its content the same way. Its `$NAME.MIN%` header, or a `G15 H`/`G16 H`/`G56 H` line,
  decides on its own. Without either, what only this control writes decides: `CALL`, `RTS`,
  the driven-tool cycles, a LAP call, a `G71`/`G72` with an end point and no `P`, a `G77` tap
  with `K`, a line that starts with `$`; six-digit `T` words, `SB=`, `V` variables and named
  sequences help. A program with nothing Okuma-only in it — plain `G`/`M` codes and
  four-digit `T` words — opens as a **Fanuc lathe program**, whatever document was open
  before it. Check the status bar.

A schedule program (`.SDF`) is not claimed by its extension, and on Windows and Linux the
Open dialog lists it only under All files. Its content decides: a `$NAME.SDF%` header line
decides for Okuma like the other Okuma headers.

**Haas, Mazak, Brother or Fanuc.** Most lines of a program of these three controls are also good
Fanuc, so they are chosen automatically **only** when the program has a code, or a code with
certain words, that only that control writes (within the first 400 non-empty lines, outside comments):

| Dialect | A block that has |
|---|---|
| **Haas** | `G154` with `P1` to `P99` |
| | `M97` with `P` |
| | `G187` with `P1`, `P2`, `P3` or `E` |
| | `G155` or `G161`–`G166` or `G169`, with both `E` and `F` |
| | `G12` or `G13` with `I`, `K`, `Q` and `D` |
| | `G150` with `P`, `Q` and `D` |
| | `G47` with `P0` or `P1`, `X`, `Y`, `J` and the text in parentheses |
| | `G70`, `G71` or `G72` with `I`, `J` and `L`, without the words a Fanuc lathe cycle writes there (`P`, `Q`, `U`, `W`, `R` among them) |
| **Mazak** | `G92.5` with `R`, `I`, `J` or `K` |
| | `G34.1` with `I` and `K` |
| | `G71.1` with `Q` |
| **Brother** | `G100` with a `T` of one to three digits |
| | `G100` with `G43`, `G44`, `G143` or `G144` and `H` |
| | `G100` with `G0` or `G1`, `X`, `Y`, `S` and `M3` or `M4` |
| | `G77`, `G78`, `G277` or `G278` with `R`, `S` and `I` or `J`, and no `F` |
| | `G177` or `G178` with `R`, `Q`, `E` and `I` or `J` |
| | `G168` with `X`, `Y` and `Q1` to `Q4` |
| | `G210` with `L31` and `P1` to `P8` |

A program with none of these opens as **Fanuc**, even if a Haas, a Mazak or a Brother wrote it: a
plain drilling program says nothing about its control. A `G100` alone or with only `X` and `Y`
decides nothing, because other controls write it for something else. A tool call such as `T1 T2 M6` is not such a
mark, because Fanuc five-axis mills write it too. For such a program click the dialect in the
status bar and choose **Haas milling**, **Mazak EIA/ISO milling** or **Brother CNC-C00
milling**, or pick a
[machine](machines.md#choosing-the-machine-for-a-document) of that dialect under **Other
machines…**. gEdit remembers the choice for the file. The files have the same extensions as
Fanuc's (`.eia` included).

**Mazak series T or Fanuc lathe.** The same rule holds for turning. A program opens as *Mazak
EIA/ISO, G-code series T* only when it has one of these four marks:

| A block that has | |
|---|---|
| `G52.5` or `G53.5` | choosing the zero points |
| `G122.1` or `G123.1` | `X` as a radius or a diameter |
| `G68.5` with `I`, `J`, `K` and `R` | a tilted plane |
| two `T` words, `M6` and `D`, in this order: `T001T002M6 D001` | a tool change of the upper turret |

These four stand only in the list of series T. `G109 L1` decides nothing, because a Mazak of series M
writes it too. One code that only series M has (`G91`, `G95`, `G43`, `G81`, `G10.9` or `G270` to
`G294`, for example) keeps a program from opening as series T, whatever else it holds. gEdit looks for
such a code in the first 400 lines that are not empty, and not in a comment or in a program name in
`< >`. `G15`, `G16`, `G68` and `G69` are codes of series M as well, but they do not count against
series T: a program with one of them and a line of the table opens as series T.

Every other turning program of such a machine opens as the **Fanuc lathe**, and one with nothing
but milling in it can open as the **Fanuc mill**: nothing in it says which control it is for. Set the dialect by hand or through a
[machine](machines.md#mazak-series-t-turning), and never as *Mazak EIA/ISO milling*.

**Mill or lathe** is decided in the same scoring. The two Fanuc profiles share everything
that makes a file Fanuc, so what separates them is the turning-specific content: a
four- or five-digit `T` word, `G50 S` or `G92 S`, `G96`/`G97`, a `G70`–`G73` block with `P`
and `Q`, a `G71`/`G72` with `U` and `R`, `G28 U`, `U`/`W` words. A milling program is
separated by `M6`, `G43 … H`, `G17` and `Y` words. A Fanuc file that shows neither goes to
the **mill**, which is the tie-break.

Two cases are decided on purpose:

- **A lathe with a Y axis.** Its milling section moves `X` and `Y` on many lines, which on any
  other program means a mill. A lathe post returns to the reference point with the
  incremental words — `G28 U0 W0`, `G30 U0. V0.` — where a mill writes `G91 G28 Z0`, so a
  reference return by `U`, `V` or `H` counts as lathe evidence, and such a program
  opens as a lathe. A return by `W` alone counts only when the block has no `G91` and no
  `P`, and not inside a `( )` comment: a boring mill's `G91 G28 W0.` or `G30 P2 W0.` is not
  lathe evidence.
- **A program of nothing but numbered blocks and `G96`/`G97`.** The Fanuc lathe and the
  Siemens turning profile read it the same way, so nothing in it decides. It opens as the
  **Fanuc lathe**, whatever document was open before it. One `;` comment, `LIMS=` or any
  other Siemens word makes it Siemens.

**Siemens milling or turning.** A file that is Siemens by its header or its words is scored
once more between the two Sinumerik profiles. The milling profile wins on what only a
milling post writes: an `M6` in a block that has no `T` number of its own (`T="DRILL_D8" M6`
counts; `T1 M6`, the Fanuc shape, does not), `CYCLE800`, `CYCLE832` and the milling cycles
(`CYCLE61`, `CYCLE64`, `CYCLE70`, `CYCLE72`, `CYCLE76`–`CYCLE79`, `CYCLE899`, `POCKET3`,
`POCKET4`, `SLOT1`, `SLOT2`, `LONGHOLE`), and a little on `G17` and `G94`. The turning profile
wins on `DIAMON`, `LIMS=`, `G96`/`G97`, `TRANSMIT`, `TRACYL` and speeds written for a numbered
spindle. A line that moves `Y` counts a little for milling and not at all for turning, so a
milling program with no header is not outscored by its own ordinary moves; a mill-turn
program moves `Y` on many lines too, and stays with turning because of its one turning word. **One turning word decides:** `DIAMON`, `DIAM90`, `LIMS=`,
`SETMS`, `TRANSMIT`, `TRACYL` or a speed or `M` code written for a numbered spindle (`S2=`,
`M2=`), outside a comment or string, sends the whole file to the turning profile, however many
milling operations it has. `G96`/`G97` alone and `DIAMOF` do not decide; a milling post that
writes `G97 S…` stays milling. A folder rule of a profile of your own still wins. A file with neither kind of evidence — a subprogram that
only moves — goes to the turning profile.

**Okuma milling or turning.** The two Okuma profiles share the extensions, the `$…MIN%` header,
`G15 H…`/`G16 H…` and every other Okuma mark, so only what a machining centre writes picks it:

- `G56 H…` on a line without `G43`/`G44` (the tool length compensation), and `G16 H0` with an
  axis word (a move in machine coordinates). `G54`–`G59` with `H` count too, much less.
- A line of area milling: `FMILR`, `FMILF`, `PMIL`, `PMILR`, `RMILO`, `RMILI` with their words,
  or `OMIT R…`.
- A little more: a drilling cycle with `R` and `M52`, `M53` or `M54`, and a `G71 Z…` alone.

What only a lathe writes takes the machining centre out: a six-digit `T` word, `G96 S…`, a
`G50 S…` speed limit, `SB=` beside a driven-tool code or an axis word, a LAP call, an arc with `L`,
the lathe thread cycles and taps, and a `G15` alone in its block. A program with **none of the
milling marks opens as the Okuma lathe**. That includes one whose only milling signs are hole
patterns (they count the same for both), `M06`, `G17` or moves in `Y`. Set the dialect by hand
for such a program: click the dialect in the status bar and choose **Okuma OSP machining
centre**, or pick a [machine](machines.md#choosing-the-machine-for-a-document) of this dialect
under **Other machines…**. gEdit remembers the choice for the file.

**Programs with no header.** A CAM post often leaves the header out, and the content then has to
decide. These shapes are read as they should be:

- **An Okuma program with no `$…MIN%` line**, only numbered blocks and modal codes, opens as
  Okuma when it carries something only this control writes: a `G13` or `G14` alone in its block
  (the turret change), an `NOEX VTLL[1]=…` block, or an `MT=`, `OS=` or `HP=` word with a whole
  number (`MT=1`; not on a `DEF` line, where Siemens declares a variable). A lone `G140` or
  `G141` helps, but less, because another control writes it too. Two things a Fanuc-style
  program writes keep it from being taken for Okuma: a `G28` with an axis word (`G28 U0 W0`;
  Okuma writes `G28` alone) and a `G15` alone in its block (Okuma's `G15` always has an `H`).
  A lathe that writes a lone `G14` and `G15` for its second spindle is therefore read as
  Fanuc. A lone `G13` or `G14` is an Okuma marker but not a certain one, so a program with it
  and none of these is read as Okuma and can be marked as a guess.
- **A Siemens milling program with no `%_N_` header** and many moves with `Y` opens as Siemens
  milling. A `Y` word counts for the milling profile; it still counts for nothing in turning,
  where a mill-turn program moves `Y` all the time.
- **A five-axis Fanuc milling program** that calls tools in blocks such as `T1205 T1310 M6` is a
  mill. A four- or five-digit `T` word in a block with `M6`, or a block with two `T` words, is
  not taken as turret-lathe evidence.
- **A `$` comment line** of another control (`$ ROUGH TURNING`) does not send the file to Okuma.

If one of these programs still lands in the wrong dialect, say so in the status bar by
choosing the right one; gEdit remembers it ([When gEdit is not sure](#when-gedit-is-not-sure)).

**If the program's own text says it is another dialect's, some cleanups refuse to run.**
Remove Comments, Renumber, Remove Block Numbers, Insert Spaces, Remove Spaces, Convert Case,
Insert and Remove Block Skip, and a script whose result replaces the program or opens as a
new one (Address arithmetic among them), all check the text
first: a header of another dialect (`BEGIN PGM`, `%NAME G71`, `%_N_…_MPF`, `%MPF100`, `;$PATH=`,
`$NAME.MIN%`), or a line only that other control writes, refuses the run and names the line, the dialect it
looks like, and the current one — with a **Change Dialect…** action, or use the status-bar
dialect item, then run again. This happens even when you chose the dialect by hand: the
check reads only the text. Remove Empty Lines, Select Tool Segment, reports (Program checks and
Extents among them) and panel scripts are never refused this way, because they change no NC text a wrong dialect could corrupt.

For a Siemens program the refusal also says which of the two Sinumerik profiles the text
looks like: milling when it has an `M6`, `CYCLE800`, `CYCLE832` or a milling cycle and none
of the turning words, otherwise turning (the dialect it names is still "Sinumerik"). The two
Siemens profiles share their grammar, so neither refuses the other's program. Okuma's own
words count as evidence too: a `G15 H…` or `G16 H…` line, a `G56 H…` line without a
`G43`/`G44` on it, and `SB=`.

**The gap that stays:** a Fanuc mill program read as Okuma is refused only when it uses `#`
variables (or a Fanuc lathe `P`/`Q` cycle). Otherwise the two cannot be told apart yet —
`T1 M6`, `G43 H`, `G54` and the drilling cycles may be written by both — so Remove Comments
or Renumber would run under the wrong dialect. Check the status bar on an Okuma-looking file
that came from a Fanuc mill post, and set the dialect by hand.

That is not only true of a fragment or a file of nothing but comments. A turning program
whose post writes short `T` words, absolute `X`/`Z` and no spindle-mode code at all can
show nothing that says "lathe", and it then opens as a mill: the turret tool changes do
not appear in the program map, and the `P`/`Q` of a `G70`–`G73` are never rewritten.
**Set the dialect by hand when the status bar shows the wrong one.** The transformations
know they are out of their depth there — renumbering or removing the block numbers of such
a program asks first and lists every `P`/`Q` it will not touch — and `Tools ▸ Built-in Commands ▸ Tool list`
says to open the file with a lathe profile.

The dialect of the document is shown in the status bar. Click it to change it — the
highlighting, the code help, the program map and everything on the NC tab switch
immediately. On Windows and Linux the dialect also decides which file type the Save As
dialog lists first (macOS lists none). On every system it decides the name Save As offers
an untitled document — `program.nc`, `program.h`, `program.min` or `program.mpf` — and the
line ending a new document starts with: CR LF, or LF on Sinumerik.

Changing the dialect changes nothing in the text.

**Save As looks again.** A file that already had a name and is saved under a different
extension — `a.nc` as `a.h` — gets its dialect detected again with the new name, the way it is
on open, and the status bar says so (`a.h now uses the Heidenhain dialect`). What keeps it from
changing: a dialect or machine you picked by hand stays with the document, and is remembered
for the new name as well; a dialect already remembered for the new name wins; an untitled
document keeps the dialect it started with; and a program whose own text says what it is
keeps its dialect under any extension. In practice only a file with nothing to say — a bare
list of moves — follows the extension.

A Fanuc lathe program is read in G-code system A or B as well. That is a setting of the
machine rather than of the file; how gEdit settles it when no machine says so is described
in [machines.md](machines.md#the-fanuc-lathe). Okuma and Sinumerik have no G-code systems to
choose between.

### When gEdit is not sure

Some programs fit none of the dialects well. They come from a control gEdit has no profile
for, for instance a conversational format with its own program start, or an old turning
control with its own cycles. gEdit still has to read them as something, so it takes the
closest dialect, and **says that it is a guess**: the dialect item in the status bar carries
a question mark, `Fanuc T?` where it would say `Fanuc T`. Hover it: *Dialect uncertain: this
program fits none of the dialects well. It is read as Fanuc T, the closest guess.
Click to choose the dialect, or keep the guess.* Opening the file also writes this once in
the status line.

What the question mark means, and what it does not:

- **It means** that the best two dialects scored almost the same and that the program has
  nothing that only one control writes. The highlighting, the program map and the code help
  follow the guess, and the meaning of a code can be wrong for the real control. Read the
  hover with that in mind, and check a scaling script's result before it goes to a machine.
- **It does not block anything.** The cleanups, the scripts and the checks run as they would
  on a sure dialect. The refusal of the [cleanups on another dialect's
  text](#which-dialect-a-file-gets) is a separate thing and works as before.
- **It never appears** on a file whose dialect you chose or kept, on a file whose folder
  rule decides, on a program with a header or a code only one control writes, on a file with
  fewer than five lines of code, or on an empty file. A Fanuc mill against a Fanuc lathe, or
  Siemens turning against Siemens milling, is a question about the machine type, not about the
  control, and does not raise it either. A very short program of nothing but positioning
  blocks, with no header, can show it: it really does look like several controls.

What to do about it:

1. Click the dialect item. The list opens with *The control that wrote this program is not
   clear. Read it as…* and, first in the list, **Keep Fanuc (ISO) lathe (the guess)** (the
   name is the guessed dialect's).
2. **Keep the guess** when it is good enough for what you do with the file. gEdit remembers
   it for this file, the question mark goes away, and it does not come back when you reopen
   the file. A program that has no name yet keeps nothing: the question mark goes, but
   nothing is remembered.
3. **Pick another dialect** when you know the control. That is remembered too, and the
   question mark goes away.
4. Close the list without a choice and nothing changes.

*Save As* looks at the program again, so a file saved under another name can show the
question mark or lose it.

## What a profile decides

| | Fanuc (ISO) mill | Fanuc (ISO) lathe | Heidenhain Klartext |
|---|---|---|---|
| File extensions | `.nc` `.tap` `.cnc` `.eia` `.iso` `.ncc` `.ptp` `.txt` | the same | `.h` |
| Comments | `( ... )` | `( ... )` | `;` to the end of the line. Text in `"` quotes is a string — a tool name, say — not a comment |
| Block numbers | `N` in front, optional | `N` in front, optional | a plain number at the start of the block, **required** |
| Block skip | `/` before or after the number, with levels | the same | `/` before or after the number |
| Decimal point | significant by default — `X10` and `X10.` are different values | **not** significant by default — both are 10 mm | not significant; a value may be written with a comma too (`X241,781`), which gEdit reads and writes back the same way |
| Words | may be packed together (`G0M1`) | the same | separated by spaces |
| Variables | `#100` | `#100` | `Q`, `QL`, `QR`, `QS` numbers |
| Continuation | — | — | a trailing `~` |
| Tool call | `M6`, with the `T` word on the same line or the last one before it | the `T` word alone: station plus offset (the digit split is a machine choice), `T0100` excluded | `TOOL CALL`, on the same line; a `TOOL CALL` that only changes the tool axis is not seen as a change |
| Axes | `X` `Y` `Z` `A` `B` `C` `U` `V` `W` | `X` `Z` `C` `Y`, with `U` and `W` as the incremental twins of `X` and `Z` by default (a machine can turn that off or add `V` and `H`), and `X`/`U` written as diameters | `X` `Y` `Z` `A` `B` `C` `U` `V` `W`; an `I` in front makes the value incremental (`IX+10`) |
| Program start / end | `O1234`, `:1234`, or a name in `<angle brackets>` / `M30`, `M2` | the same | `BEGIN PGM name` / `END PGM` |
| Renumber defaults | start 10, step 10, no padding, at most 99999 and then starting over, restart at each program start, skip `%`, `O` and comment lines | the same | consecutive from 0, step 1 |
| Jumps that point at a block number | `M98 Q`, `GOTO`, and `M99 P` into the one program of the file that calls this one are rewritten; `M98 P… Q…` and the `P`/`Q` of `G70`–`G73` are listed, never rewritten | `M98 Q`, `G70`–`G73` `P`/`Q`, `GOTO`, and `M99 P` into the one program of the file that calls this one are rewritten; `M98 P… Q…` is listed, never rewritten | none — `CALL LBL` points at a label, not at a block number |
| Code help entries | 173 codes (7 not verified yet) and 25 addresses | 175 codes (10 not verified yet) and 26 addresses in system A, 177 codes (7 not verified yet) in system B | 159 codes (none not verified yet) and 44 addresses |

And the profiles of the other two controls (the Sinumerik milling profile has the same
columns as the turning one, with the differences in
[Milling on Sinumerik](#milling-on-sinumerik)):

| | Okuma OSP lathe | Okuma OSP machining centre | Sinumerik 840D (turning) |
|---|---|---|---|
| File extensions | `.min` `.sub` `.ssb` — they decide the dialect on their own | `.min` `.sub` `.ssb`, the same as the lathe: the content tells them apart | `.mpf` `.spf` |
| Comments | `( ... )` | `( ... )` | `;` to the end of the line. Text in `"` quotes is a string, not a comment, and a `;` inside it is just a character |
| Block numbers | `N` in front, optional: up to four digits, or a **name** that starts with a letter (`NLAP1`). A space has to follow it | `N` in front, optional: up to **five** digits, or a name that starts with a letter. A space has to follow a name | `N` in front, optional, or a **main block** number `:20`. A label `NAME:` at the start of a block is a jump target of its own |
| Block skip | `/` at the very start of the block or directly after the sequence number, no levels | `/` at the very start of the block, or `/1` to `/9` | `/`, or `/0` to `/9` with a level, in front of the block |
| Decimal point | **never** significant: the machine's unit system scales every number, with a point or without — see [machines.md](machines.md#okuma-the-unit-system-scales-every-number) | a machine choice: see [the presets](#presets-the-unit-system-of-the-machine) | not significant: `X10` and `X10.` are both 10 mm. The control's own language has no reading in increments, so no machine changes that |
| Words | separated by spaces in the manual's own examples; gEdit also reads them packed | separated by spaces; gEdit also reads them packed | separated by spaces; packed single-letter words (`G1X10`) are read too |
| Variables | `V1`…, system variables such as `VZOFZ`, and names of the program's own (`DIA1`) | `VC1`…, system variables such as `VZOFZ[1]`, and names of the program's own | `R1`…, `$` system variables (`$AA_IM[X]`), `DEF` variables and other names |
| Continuation | a line that starts with `$` continues the block above it | a line that starts with `&` or `$` continues the block above it | — |
| Tool call | the `T` word alone: three or four digits (station, offset; `T100` is station 1), or six (nose-radius set, station, offset), with three-digit offsets as a machine choice; not the `T` of `G73` and `G74`, not station `00`; beside another cycle code (`G71`, `G180` …) gEdit cannot say whether it calls a tool and shows it as one it cannot read; on a lathe with a tool changer also `TL=`, `TD=` and `TS=` | `T` (up to four digits) prepares the next tool, `M06` changes it | every `T` word except `T0`: `T3`, `T="NAME"`, `T1=5` for spindle 1; never a `T` inside a string. With tool management on, `T=5` is a magazine location, which gEdit shows as tool 5 |
| Axes | `X` `Z` `C` `Y`; `X` is a diameter, in incremental mode too. `U` and `W` are finish allowances, not incremental moves | `X` `Y` `Z` `A` `B` `C` `U` `V` `W`; no diameter axis | `X` `Z` `C` `Y`; `X` is a diameter while diameter programming is on, which is how a program is assumed to start |
| Program start / end | `O` plus up to four letters or digits, on a line of its own / `M02`, `M30`, and `RTS` for a subprogram | `O` plus up to four letters or digits, on a line of its own / `M02`, `M30`, and `RTS` for a subprogram | the `%_N_NAME_MPF` or `%NAME_MPF` header or `PROC name` / `M30`, `M2`, and `M17` or `RET` for a subprogram |
| Renumber defaults | start 10, step 10, no padding, at most 9999 and then it stops, restart at each `O` program, skip `$`, `%`, `O` and comment lines; a name such as `NLAP1` is never renumbered | start 10, step 10, no padding, at most 99999 and then it stops, restart at each `O` program, skip `$`, `&`, `%`, `O` and comment lines | start 10, step 10, no padding, at most 2147483647 (the control's limit) and then it stops (the control wants every number once), restart at each program start, skip `%`, `;`, `PROC`, `DEF` and `EXTERN` lines; a label is never renumbered |
| Jumps that point at a block number | `GOTO N…`, `IF […] N…`, and a LAP call (`G85`–`G88`) whose shape starts at a numbered block; always a block of the program they stand in (`CALL O…` names a program, no block) | `GOTO N…` and `IF […] N…` | `GOTOF`, `GOTOB`, `GOTO` and `GOTOC` followed by `N…` or by a main block `:20`; a jump to a label goes by its name |
| Code help entries | 233 codes (6 not verified yet) and 50 addresses | 617 codes (14 not verified yet) and 29 addresses | 372 codes (3 not verified yet) and 20 addresses, for turning and milling alike |

**Mazak series T** has the values of the Fanuc lathe column; what differs is in [its
section](#the-mazak-series-t-turning-profile). **Heidenhain DIN/ISO** is not in these tables; its [own section](#heidenhain-diniso) says
what it decides.

The extensions row is what the Open and Save As dialogs list for each dialect on Windows
and Linux; which of them count in detection is under
[Which dialect a file gets](#which-dialect-a-file-gets). The renumber defaults are what the
Renumber dialog offers the first time. After that it opens with what you used last,
whatever the dialect — see [transformations.md](transformations.md#renumber-blocks).

"Not verified yet" means the project wrote the entry but has not been able to check it
against the control's own documentation: the hover leaves it out and the completion list
marks it (see [Code help](README.md#code-help)). On the Okuma lathe that is six entries: `G36`/`G37`,
whose format no manual gives, `G107`/`G108`, and `G142`/`G143`, which only an older code
table names; on Sinumerik it is three: `G942`, `G952` and `M19`; on Klartext there is none: `M89`
is the modal cycle call, which calls the cycle defined last after every positioning block
until `M99` or the next cycle definition.

The decimal-point row says "by default" for the two Fanuc profiles because there it **is** a
machine setting: choosing a machine changes it, in either direction. On Sinumerik it is
not — the control's own language reads every number as written. On Okuma the point never
changes a value, but the machine's unit system decides what every number is worth — see
[machines.md](machines.md#okuma-the-unit-system-scales-every-number). On Klartext, a value
may be written with a decimal comma instead of the point — the owner's published CAM output
mostly does — and gEdit reads either one; a value keeps whichever mark it was written with
when a script rewrites it.

**Typing.** Every shipped profile also decides two things about how the editor behaves while
you type, and they are the same on all thirteen: letters typed in code are made upper case (a
comment, a string and free text are left as typed), and a key press that would run two
blocks together is refused. See [Typing](README.md#typing-forced-upper-case-and-no-accidental-joins);
a profile of your own can change either one.

The program map lists what each profile calls worth listing:

- for **Fanuc**, the program number, whole-line comments, `M0`/`M1` stops, subprogram calls
  (`M98`, `G65`, and `M198` from a memory card or data server) and the program end;
- for **Klartext**, the `*` section headings, `;` comments, the program header, labels,
  subprogram calls, `STOP` and the program end;
- for **Heidenhain DIN/ISO**, the first line, `;` comments and `* -` headings, labels (not
  `G98 L0`), label and program calls, `G38`, `M0` and `M1` stops, and the program end;
- for **Fagor**, the parts of the file (`%NAME`, `%L NAME`), whole-line comments, the text of
  `#MSG ["…"]`, `[NAME]` labels, calls (`L`, `LL`, `#CALL`, `#PCALL`, `#MCALL`, `#EXEC`), `M0` and `M1`
  stops and the ends (`M30`, `M2`, `M17`, `M29`, `#RET`);
- for **Okuma**, the `O` program names, the operation comments (a whole-line comment, or a
  sequence number with nothing but a comment behind it, as in `N2 (CENTRE DRILL)`), named
  sequences such as `NLAP1`, `CALL O…` and `MODIN O…`, the G-code macro calls (`G161`–`G176`,
  `G205`–`G214`), `M00`/`M01` stops and the ends (`M02`, `M30`, `RTS`). A line lists one
  item, and a named block that ends the program (`NEND M02`) is listed as the end, with
  the name in its text. On the **Okuma machining centre** the calls are `CALL O…`, `MODIN O…`,
  the macro codes `G101`–`G120`, `G301`–`G399` and `G501`–`G580` and `M201`–`M210`;
- for **Sinumerik**, the `%_N_…` header and `PROC`, labels, whole-line `;` comments (lines of
  `-`, `*`, `=` or `_` left out), the text of every `MSG("…")`, subprogram and cycle calls,
  `M0`/`M1` stops and the ends (`M30`, `M2`, `M17`, `RET`).

Tool calls are in all of them.

**A Fanuc program can be named instead of numbered.** `<PARTS_1>` in angle brackets, at the
start of a program or right after `M98`, `M198`, `G65`, `G66`, `G66.1`, `M96`, `G72.1` or `G72.2`, is
read as one name — up to 32 letters, digits, `-`, `+`, `_` and `.` — never letter by letter.
It starts the program the way `O1234` does, `M98 <PARTS_1>` calls it, the map shows the name
as written, and the cleanups and scripts leave its letters and digits alone: scale feed does
not rewrite an `F12` inside `<CHAMFER_F12>`, and on the lathe a name holding `T12` is not a
tool change. Convert Case still changes a name's letters, so a shop whose names are
case-sensitive should leave one alone rather than run it through that cleanup.

**Words that are not axis words.** What the editor reads as one word, not letter by letter:
the Fanuc macro functions and print commands (`FIX[#2]`, `SQRT[…]`, `POPEN`, `DPRNT[…]`) are
keywords, and no `X` hides in `FIX`; on Klartext the `PLANE` forms and their words (`TURN`,
`STAY`, `MB MAX`, `SEQ+`), the `FUNCTION TCPM` words (`F TCP`, `AXIS POS`, `PATHCTRL AXIS`)
and `REFPNT TIP-TIP` are keywords too. The Fanuc `;` is the end-of-block character and not an
unknown mark. A block can carry several block-skip marks (`/1 /3`); each is read as a mark. Renumber keeps every skip level in its place: `/1/2 N20` stays `/1/2 N110`.

## The Haas milling profile

*Haas milling*, `Haas` in the status bar, is for milling programs of the Haas control of the
2006 generation. It is a child of the Fanuc mill profile: the comments, block numbers, map,
cleanups and checks work as for Fanuc unless this section says otherwise. The lathes and the
newer control generation are **not covered**.

It was written from the Haas operating manual and training booklet of that generation. Only
part of the operating manual could be read, so many codes below `G154` rest on the training
booklet alone. **Nothing was tried on a machine, and no program written by a CAM system for this
control was available**: the code help and the commands rest on the manuals only. Check against
your own control.

**How it is chosen:** see [Which dialect a file gets](#which-dialect-a-file-gets). In the dialect
list it stands under its own name, **Haas milling**, after *Fanuc (ISO) · mill* and
*Fanuc (ISO) · lathe*.

**What the program writes.**

- **One `M` code in a block.** Check Program reports a second one.
- **Tool change** with `M6`, and also with `M16`.
- **Subprograms.** `M98 P…` calls a program, `L` repeats it. `M97 P…` calls a part of the same
  program that starts at block `N…` and ends at `M99`. `G65` and `G66` call macros, `G150 P…`
  names the program that holds a pocket contour.
- **Block numbers that are pointed at.** Renumber rewrites the `P` of `M97` and `M96`, and
  `GOTO`; an `M99 P…` in a main program is reported and not renumbered.
- **Compare** and **Remove Comments** keep the parenthesised text of `G47`, `M95` and `M109`,
  which is data and no comment.

**Codes.** gEdit knows 285 codes (8 not verified yet) and 26 addresses for this dialect. The
Haas file adds 115 entries, replaces 33 Fanuc ones and removes three: `G7.1`, `G12.1` and
`G13.1`, which this control writes as `G107`, `G112` and `G113`. There are 37 templates
([Writing with templates](templates.md#what-ships)). Every Haas entry and template is marked
*Review pending*.

**Settings.** Choose a machine to tell gEdit how your control reads a number without a decimal
point. The presets, which are gEdit's own reading of the manual and marked *verify*:

| Preset | Positions | Feeds |
|---|---|---|
| **Setting 162 off** (assumed) | `X50` is 0.050 mm or 0.0050 inch; `X50.` is 50 mm | follow setting 77 |
| **Setting 162 on** | `X50` and `X50.` are both 50 mm | follow setting 77 |

The choice for feeds is separate: **Setting 77 off** (assumed: `F12` is 0.0012 per minute,
`F12.` is 12) or **Setting 77 on** (`F12` and `F12.` are both 12). `G4 P500` waits 0.5 s. A
Fanuc mill machine can also be chosen for a Haas program, and your default Fanuc mill machine
is used when you have none for Haas; its number reading then replaces these presets, so check
which machine the status bar names.

A script of your own, or a demo script, that lists `fanuc-gcode` is not offered on this
dialect: add `haas` to its `profiles` ([Scripts](scripts.md)).

### What the commands do on Haas

The tool list, Check Program, Extents, the Backplot and the scripts run on these programs.
Where a command cannot read a block safely it refuses or leaves it and says so.

**What they take into account.**

| In the program | What happens |
|---|---|
| A repeat `L` on a drilling or five-axis cycle | Counted: the positions after `G91 … L5` are those of the fifth hole. `L` is not a repeat on `G12`, `G13` or `G70`–`G72`, and `K` is never one |
| A repeat `L` on a full circle written with `I`, `J`, `K`, with its rise as an increment (`G91 G3 I-10. Z2. L6`) or no rise | Counted: positions, Extents, Statistics and Time and Expand Drilling Cycles use all six turns |
| A probing move `G31`, `G36`, `G37` | The position after it is not known, so a change that needs it is refused |
| Mirror by axis, `G101` / `G100` | The blocks are refused until every mirrored axis is switched off |
| `G154 P1`, `P2`, … | Extents gives each work offset its own rows |
| A position after `M97`, `M98`, `G150` or `G188`, or at a block that `M96`, `M97`, `M98 Q` or `M99 P` jumps to by its number | Not taken for known until the program writes it |
| A part behind `M30` that `M97` calls | Check Program reads it with the spindle of its call |
| `M101 I…`, `M102 I… J…` | The words are times in seconds: Rotate and Mirror leave them |
| Address Arithmetic | A count (`L`, `K`, the `P` of `M97` or `G187`, …) chosen together with an axis or an arc centre is left as written and listed. Chosen on its own, it is calculated |
| `G43.4` under Translate | The note speaks of the table coordinate system; no Haas manual names the setting, so none is named |

**Refused or left.**

| Blocks | Why |
|---|---|
| Expand Drilling Cycles writes out `G73` (with `Q`), `G81` and `G85`. The other cycles, `G83` among them, and a `G73` with `I`, `J`, `K` or `P`, are refused | The control's settings change how they move (setting 52 for `G83`), or gEdit has no description of them |
| An arc with `L` that is not such a full circle (a partial arc, an arc with `R`, or a rise written as a position that changes) | How the runs go is not known: the arc is "not resolved" in Extents, Statistics and Time and the Backplot, and a change that needs its end is refused |
| A straight move with an `L` other than 1 (`G91 G1 X10. L3`) | Whether the control repeats the block is not known, so gEdit takes the end of an incremental move as unknown. Extents and Statistics and Time name the block, the Backplot lists it under *Not drawn*, and a change that needs that end is refused. A move to an absolute position is read as before |
| Pockets, circles, hole patterns and engraving (`G12`, `G13`, `G70`–`G72`, `G47`, `G150`) | gEdit does not work out their size. Extents counts X, Y and the depth as not resolved, the position after the block is unknown, and the Backplot leaves the block out and says so |
| From `G51`, `G68`, `G101` or `G107` until it ends | Scaling, rotation, mirror or cylindrical interpolation is in force |
| A tapping cycle or a thread | Scale Feed and Scale Spindle Speed leave its feed and speed |
| `G150 P` under Address arithmetic | The contour program is not moved, so the block is left and listed |
| Blocks behind a local call, on a program with a rotary axis | The `A`, `B` or `C` position is unknown until written, so Rotate or Mirror can refuse them |

**Settings that change the meaning.** gEdit cannot tell how your control is set. With
**setting 29** on, `G91` holds for its own block only, and gEdit reads it as staying in force.
With **setting 33** set to another reading, `G52` and `G92` mean something else.

### Haas: check these by hand

gEdit does not handle these. Check the result of a command where your program does one of
them.

- **`G91` under setting 29:** in `G91 X10.` / `X20.` the second block is read as a distance,
  although your control may read it as a position.

## The Mazak EIA/ISO milling profile

*Mazak EIA/ISO milling*, `Mazak` in the status bar, is for **EIA/ISO** milling programs.
It covers **G-code series M**, the milling list. Mazatrol conversational programs are not covered.
Turning is not covered either: gEdit names the turning cycles of series M (`G270` to `G294`) and
reads nothing out of them. For the turning list, G-code series T, there is
[a dialect of its own](#the-mazak-series-t-turning-profile). It is a child of the
Fanuc mill profile: the comments, block numbers, map, cleanups and checks work as for Fanuc
unless this section says otherwise.

It was written from the Mazak programming manuals (Fusion 640M, Matrix, Matrix 2 and SmoothG),
which differ in places; the code help says so where it matters. **Nothing was tried on a
machine, and no program written by a CAM system for this control was available**: the code help
and the commands rest on the manuals only. Check against your own control.

**How it is chosen:** see [Which dialect a file gets](#which-dialect-a-file-gets). In the dialect
list it stands under its own name, **Mazak EIA/ISO milling**, after *Fanuc (ISO) · mill*,
*Fanuc (ISO) · lathe* and *Haas milling*.

**What the program writes.**

- **Up to four `M` codes in a block**, and numbers of up to nine digits.
- **Tool change** with `M6`. The **first** `T` of the block is the tool put in the spindle, a
  second `T` is the next one (`T01 T02 M6`), and a suffix such as `T10.01` is kept.
  `T0 T0 M6` empties the spindle.
- **Program end** also with `M998` (go on with another program) and `M999`.
- **Subprograms.** `M98 P…` calls a program, `M98 H…` a block of the same program. Renumber
  rewrites `H` for the program's own blocks; with `P` or a name in `<…>` it points into the
  called program and is left as written.

**Codes.** gEdit knows 245 codes (7 not verified yet) and 26 addresses for this dialect. The
Mazak file adds 67 entries, replaces 80 Fanuc ones and removes 26 that the Mazak manuals do not
list, and a control of this kind answers a code outside its list with an alarm: `G2.3`, `G2.4`,
`G3.3`, `G3.4`, `G4.1`, `G5.1`, `G5.4`, `G8`, `G25`, `G26`, `G28.2`, `G30.2`, `G41.3`, `G41.6`,
`G42.6`, `G53.2`, `G53.6`, `G69.1`, `G72.2`, `G80.4`, `G80.5`, `G81.4`, `G81.5`, `G92.1`, `G160`
and `G161`. There are 43 templates ([Writing with templates](templates.md#what-ships)).
Every Mazak entry and template is marked *Review pending*.

**Settings.** Choose a machine to tell gEdit how your control reads a number without a decimal
point. The presets are gEdit's own reading of the manuals and marked *verify*:

| Preset | A position | A point-less feed |
|---|---|---|
| **Steps of 0.0001 mm** (assumed; parameter F91 bit 0 at 0) | `X50` is 0.0050 mm; `X50.` is 50 mm | per minute 1 mm (`F200` is 200); per revolution 0.0001 mm (`F2500` is 0.25) |
| **Steps of 0.001 mm** (F91 bit 0 at 1) | `X50` is 0.050 mm; `X50.` is 50 mm | as above |
| **Whole millimetres** (F91 bit 5) | `X50` and `X50.` are both 50 mm; `G4 X500` waits 0.5 s | as written |

A Fanuc mill machine can also be chosen for a Mazak program, and your default Fanuc mill
machine is used when you have none for Mazak; its number reading then replaces these presets,
so check which machine the status bar names.

A script of your own, or a demo script, that lists `fanuc-gcode` is not offered on this
dialect: add `mazak` to its `profiles` ([Scripts](scripts.md)).

### What the commands do on Mazak

The tool list, Check Program, Extents, the Backplot and the scripts run on these programs.
Where a command cannot read a block safely it refuses or leaves it and says so.

**What they take into account.**

| In the program | What happens |
|---|---|
| A repeat `L` on a drilling cycle | Counted: the positions after `G91 … L5` are those of the fifth hole. A tapping cycle is counted too |
| Turns `P` of a full circle helix (`G2 X0. Y0. Z-12. I10. J0. P6`) | Counted: Statistics and Time gives the length of all six turns |
| A probing or skip move `G31`, `G31.1`–`G31.3`, `G37` | The position after it is not known, so a change that needs it is refused |
| A position at a block that `M98 H` or `M99 P` jumps to by its number | Not taken for known until the program writes it |
| A part behind `M30` that `M98 H` calls | Check Program reads it with the spindle of its call |
| Mirror by axis, `G51.1` / `G50.1` | The blocks are refused until every mirrored axis is switched off |
| `G66`, `G66.1` and `G130` (a macro at every following position, until `G67`) | The blocks behind them are refused |
| `M998 S…` | The `S` is a program number: Scale Spindle Speed leaves it as written |
| Address Arithmetic | A count (`L`, the `P` of `M98` or `G61.1`, `H` of `G84`, …) chosen together with an axis or an arc centre is left as written and listed. Chosen on its own, it is calculated. A hole pattern (`G34.1`, `G35`, `G36`, `G37.1`) is left whole |
| `G43.4` under Translate | The note names the Mazak setting, F85 bit 2 = 0 |

**Refused or left.**

| Blocks | Why |
|---|---|
| Expand Drilling Cycles: every drilling and boring cycle | A cycle block without a position only stores its data on this control, which gEdit cannot write out. Nothing is changed |
| Hole patterns (`G34.1`, `G35`, `G36`, `G37.1`) and the block behind them | gEdit does not work out the positions of the pattern. Extents counts X, Y and the depth of the holes as not resolved |
| An arc with `P` other than 1 that is not a full circle written with `I`, `J`, `K` | How the turns are counted is not known: the arc is "not resolved" in Extents, Statistics and Time and the Backplot |
| The turning cycles of series M: `G270`–`G276`, `G283`–`G285`, `G284.2`, `G287`–`G289`, `G288.2`, `G290`, `G292`, `G294` | They have the numbers of series T plus 200. Whether `X` is a diameter or a radius is a setting (`G10.9`), so Translate, Rotate and Mirror refuse the blocks, Extents calls their positions not resolved, and Statistics and Time does not time them. Renumber does not follow the block numbers in `P` and `Q` of `G270` to `G273`: correct them by hand |
| A dwell `G4` under `G95` | It counts spindle turns there, unless parameter F92 bit 2 is 1: Statistics and Time lists it instead of timing it as seconds |
| Spirals `G2.1`, `G3.1` and the blocks behind them until `G0`–`G3`, `G6.1` or `G33` | A selection behind a spiral would turn the wrong centre. |
| `G5 P2` to `P0` (high-speed mode) | The control reads positions there as increments, even under `G90` |
| Tilted planes, `G92.5` turns, the faces `G17.1`–`G17.5` | A coordinate frame is in force. After `G17.1`–`G17.5` gEdit refuses to the end of the program |
| Tapping cycles | Scale Feed and Scale Spindle Speed leave the pitch and the speed |
| `E` of `G77`, `G79` and `G85`, a second feed | Scale Feed leaves it as written and reports it |
| Blocks behind a local call, on a program with a rotary axis | The `A`, `B` or `C` position is unknown until written, so Rotate or Mirror can refuse them |

### Mazak: check these by hand

gEdit does not handle these. Check the result of a command where your program does one of
them.

- **A second feed `E`** (`G77 … F100. E500.`): at 50 % `F` is halved and `E` is not. gEdit
  says so in a note.
- **The dwell `P` of a drilling cycle under `G95`:** it is a time or a number of spindle turns. The
  manual does not say which of the two the feed mode picks.
- **Behind a spiral,** a hole pattern or cycle with no `G0` or `G1` in front of it is left out
  too, more than is needed.

## The Brother milling profile

*Brother CNC-C00 milling*, `Brother` in the status bar, is for milling programs of Brother
machining centres with the CNC-C00 control. It is a child of the Fanuc mill profile: the
comments, block numbers, map, cleanups and checks work as for Fanuc unless this section says
otherwise.

It was written from the CNC-C00 manuals of the S500X1 and S700X1 (2012 to 2014). The older
CNC-A00 and CNC-B00 controls, and machines from 2015 on, are covered **only as far as they agree
with these**. **Nothing was tried on a machine, and no program written by a CAM system for this
control was available**: the code help and the commands rest on the manuals only. Check against
your own control.

**How it is chosen:** see [Which dialect a file gets](#which-dialect-a-file-gets). A program
opens with it only when a block has one of the marks in that table, mostly a `G100` together
with a tool number or a length offset. Any other program opens as **Fanuc**: set the dialect in
the status bar, or pick a [machine](machines.md#choosing-the-machine-for-a-document) of this
dialect. One common form of the tool change is **not** recognised, because its marks stand in
separate blocks: `T1`, then `G100 X… Y…`, then `G43 H1 …`. In the dialect list it stands under
its own name, **Brother CNC-C00 milling**.

**Where it differs from Fanuc.** Read these first if you come from Fanuc.

- **A number without a point is whole units** at the factory setting: `X50` is 50 mm, `F200`
  is 200 mm/min, and `G4 P500` waits **500 seconds**, not half a second. A machine parameter
  can change this (see Settings below).
- **No `G20` or `G21`.** Millimetres or inches are set in the machine, and the control stops
  with an alarm on these codes.
- **Tool change with `G100`**, which also moves to the next position in the same block. `M6`
  does the same. The tool is the `T` of the block, or the last `T` before it. `L` in the block
  names the tool after this one.
- **A program has no `O` number** of its own; its number is the name of the file.
- **Subprograms in the same file** stand behind `M30` and are called with `M98 H…`, the block
  number to start at. `M98 P…` calls another program, and `L` gives the count.
- **`K` repeats a drilling or tapping cycle.** In a cycle, `L` is a feed (`G81`) or a spindle
  speed (tapping), not a count.
- **Up to three `M` codes and 128 characters in a block.** Check Program reports more.

**Codes.** gEdit knows 325 codes (8 not verified yet) and 26 addresses for this dialect. The
Brother file adds 204 entries, replaces 71 Fanuc ones and removes 52 that the control does not
have, among them `G20`, `G21`, `M29`, tool centre point control (`G43.4`, `G43.5`) and the
tilted plane (`G68.2`, `G53.1`). There are 30 templates
([Writing with templates](templates.md#what-ships)). Every Brother entry and template is marked
*Review pending*.

**Settings.** Choose a machine to tell gEdit how your control reads a number without a decimal
point. The presets are gEdit's own reading of the manuals and marked *verify*:

| Preset | Positions | Feeds and dwell |
|---|---|---|
| **Whole units** (assumed, the factory setting) | `X50` and `X50.` are both 50 mm | `F200` is 200 mm/min; `G4 P500` waits 500 s |
| **Smallest step** | `X50` is 0.050 mm; `X50.` is 50 mm | `F200` is 2 mm/min; `G4 P500` waits 0.5 s |
| **Smallest step with the option for finer steps** | `X50` is 0.0050 mm; `X50.` is 50 mm | `F200` is 0.2 mm/min; `G4 P500` waits 0.5 s |

The feed has its own choice (**Point-less feeds**), because the control has a separate
parameter for it. A Fanuc mill machine can also be chosen for a Brother program, and your
default Fanuc mill machine is used when you have none for Brother; its number reading then
replaces these presets, and a Fanuc reading of `X50` is usually 0.050 mm. Check which machine
the status bar names. On whole units, Compare still shows `X50` against `X50.` as a change.

A script of your own, or a demo script, that lists `fanuc-gcode` is not offered on this
dialect: add `brother` to its `profiles` ([Scripts](scripts.md)).

### What the commands do on Brother

The tool list, Check Program, Extents, the Backplot and the scripts run on these programs.
Where a command cannot read a block safely it refuses or leaves it and says so. What it does
not notice is under [Brother: check these by hand](#brother-check-these-by-hand).

**What they take into account.**

| In the program | What happens |
|---|---|
| `G100` and `M6` | Counted as tool changes. Their `X`, `Y`, `Z` are positions that Translate, Rotate and Mirror change; `R` is left as written. They end the drilling cycle, cutter compensation and the length offset |
| `L` in `G100` or `M6` (the next tool) | The tool list, the program map and the outline read it, so a later change without `T` shows that tool. `L0` unloads; an `L` written as a variable is reported as unreadable |
| A drilling cycle straight after `G100 T1 X… Y… G43 Z… H…` | Expand Drilling Cycles writes it out from the positions the tool change writes. An axis the block does not write, or writes under `G91`, stays unknown |
| `M410`, `M411` (pallet change) | They take `Z` to its zero point. Expand Drilling Cycles refuses a cycle behind them until `Z` is written again |
| `M200` (tool breakage check with a return move) | The manual of the control does not say where `Z` stands behind it, so gEdit takes it as not known: Expand Drilling Cycles refuses a cycle until `Z` is written again |
| `M203 P…` (tool breakage check by a subprogram) | A subprogram call, like `M98`: the positions behind it are not known until the program writes them |
| A repeat `K` on a cycle | Counted: the positions after `G91 … K5` are those of the fifth hole. `L` in a cycle is never a repeat |
| `M98 H` without `P`, `M99 P`, `GOTO` | Renumber rewrites the block number they point at. With `P`, `H` points into another program and is left as written |
| Mirror by axis, `G51.1` / `G50.1` | Changes inside are refused until every mirrored axis is switched off |
| `M19`, `M111`, `M142` | Check Program knows that they stop the spindle, so a cut behind them is reported |
| `M303` to `M305` without `M142` | Check Program reports them |
| `G60`, `G100`, `M6` | Statistics and Time counts their travel at rapid |
| Spiral with `Q` (`G2`, `G3`) | Multiplying X and Y leaves the block and warns |
| Address Arithmetic | A count (`L`, `K`, …) or the angle `R` of `M19` chosen together with an axis is left as written and listed |
| `I`, `J` of the two-wall cycles (`G181`, `G182`, `G185`, `G186`, `G189`) | They are levels on `Z`: left as written and listed when `X` or `Y` is multiplied or divided, and changed with `Z` when `Z` is chosen |
| A feed in another word than `F` (`E` and `L` of the drilling cycles, `E` of the drill-and-tap and boring cycles) | Scale Feed changes only `F` and names it. `L` is never scaled |
| `G4` with `P` or `X` | Statistics and Time counts the dwell. A block with both is listed as not readable |
| `M98 P…` lines behind `M30` | No error. Any other line behind `M30` is still reported |
| A stored drilling cycle that goes on under `G90` or `G91` | `R` and `Z` stay where they were written |
| **Compare** and **Remove Comments** | Keep the comment on the program number line, the message texts of `#3000`, `#3006` and `#6000`, and a `%` inside a comment |

**Refused or left.**

| Blocks | Why |
|---|---|
| Expand Drilling Cycles writes out `G73` and `G83` (with `X Y Z R Q F K` only), `G81` (`X Y Z R F K`) and `G82` (the same and `P`) | A block with `W`, `V`, `E` or `L`, or with `P` outside `G82`, is refused, also when you select only the holes behind it. So are `G73` and `G83` without `Q`. The other cycles are not described well enough to write out |
| Expand Drilling Cycles at a block that a jump, a call or a skipped block can reach, where the ways differ | Refused until the program writes the level again |
| `G53` under `G91` (a distance) | Rotate and Mirror refuse |
| A drilling cycle after `G12`, `G13`, `G133`, `G134`, `G173` or `G183` | gEdit does not know the depth where the tool stands then |
| Hole patterns `G36` to `G39` | Translate moves them; Rotate and Mirror refuse. For the commands that change the program the position after them is unknown |
| Hole patterns in the reports | Extents counts every hole with the depth of the stored cycle, and the Backplot draws `G36` to `G38`; it lists `G39`, because the order of its holes is not known. A pattern with a variable, under `G91` or under a rotation is "not resolved". Statistics and Time does not estimate a pattern |
| Corner and slot measuring `G121`, `G122`, `G123`, `G129` | Translate, Rotate and Mirror refuse |
| `G120` other than zero | It counts from the point a measurement has stored, not from the zero point, and gEdit cannot tell whether that point moves with the path: Translate in an axis it writes and Rotate refuse. The reports call it not resolved |
| `G102`, `G103`, `G202`, `G203` (arcs on another plane, until `G0` to `G3`) | Changes to them are refused, the position is unknown afterwards |
| Thread turning `G392`, `G376` | Not moved, turned or mirrored |
| Probing moves `G31`, `G131`, `G132` | The position after them is not known, so a change that needs it is refused |
| From `G51`, `G68` or `G168` until it ends | Scaling or rotation is in force |
| `G141`, `G142` | Mirror refuses the program |
| The spindle speed `L` of a drill-and-tap cycle | Scale Spindle Speed changes only `S` |
| A tapping cycle or a thread | Its pitch and speed are left |
| Spirals and cones (`G2`, `G3` with `L`, `Q` or the third centre letter, such as `K` under `G17`) | Extents and Statistics and Time call them "not resolved", and the Backplot lists them under *Not drawn* |

### Brother: check these by hand

gEdit does not handle these yet. Check the result of a command where your program does one of
them.

**A report can be wrong or incomplete.**

- **Check Program** warns after a tool change under `M142` that the spindle was not started,
  although the change does not stop the turning spindle.
- **Alarms Check Program does not report:** some codes under scaling, mirroring or rotation
  (`G10 L2`, `L20`, `L98`, `L99`, corner `C` and `R`, spiral and cone), and `G17` to `G19` under
  `G68`. It allows three `M` codes in a block although your control may be set to one.

**A code of your own machine.**

- **Macro calls set up as a G or M code.** The settings of a CNC-C00 can give a G or an M number to a
  macro program. gEdit cannot know these numbers: it reports the code as unknown and leaves its words.
  With call type 2 in the settings the macro runs again after every block that follows, until `G67`. You can
  describe such a code in [a code file of your own](profiles.md), with `wordsAreData` and `call`, and for
  call type 2 with the members that `G66` has in the built-in set.

**Refused more than needed.**

- **Expand Drilling Cycles** leaves `G85`, `G89`, `G177`, `G178` and a `G81` with `W` or `E` as
  written: it knows only the feed in `F`, and these cycles cut part of the way at another feed.
- **Address Arithmetic on `Z`** in a cycle block with `E` or `W` leaves the whole cycle, with a
  warning.

## The Fanuc (ISO) lathe profile

Fanuc-style turning programs get a profile of their own. It is a child of the mill profile —
the same comments, the same block numbers, the same cleanups — and it changes the handful
of things that are genuinely different about turning.

**The tool word changes the tool.** A turret lathe has no `M6`. The profile reads a `T` word
as station plus offset, and with no machine chosen the length of the word decides:

| Digits | Read as | Example |
|---|---|---|
| one or two | the station on its own | `T1`, `T12` |
| three or four | station, then a two-digit offset | `T101` is station 1, offset 01; `T0101` is station 1, offset 01 |
| five | a two-digit station, then a three-digit offset (2 + 3) | `T12012` is station 12, offset 012; `T21000` is station 21 |

A word whose offset digits are all zero — the `T0100` in a retract block, the `T12000` of a
five-digit post — cancels the offset rather than changing the tool, and is left out of the
program map, out of `F7` tool-change navigation and out of the tool list. There are two
exceptions that hold on every reading. **A zero offset next to `M6` is a tool change**: on a
mill-turn, `M06 T21000` loads tool 21 into the milling spindle. And **a machining block
with a three-digit `G` code has no tool change**: in `G183 Z-5. T5 F20` the `T` is a parameter of
the builder's cycle, not a tool. Without an axis word (`G180 T0202`) only the machine's own manual
says whether the `T` calls a tool: unless it names the tool in use, the program map and the Tool
List show it as a tool they cannot read. The control's own three-digit codes (`G107`, `G112`, `G113`,
`G250`, `G251`, the aliases of `G07.1`, `G12.1`, `G13.1`, `G50.2` and `G51.2`) are not builder
cycles: in `G112 T0101` the `T` is still a tool change. A `T` word of six or more digits satisfies none of these forms
and is left as it is. A word whose tool part is all zeros (`T00100`, `T0001`; under the 2 + 3
setting also `T0101`) keeps the tool and changes only the offset: it is no tool change on any
setting.

The split into station and offset is a setting of the machine's tool offset memory, so it
is a **machine choice**, *Tool word: offset digits* ([machines.md](machines.md#the-fanuc-lathe)).
The default is the reading by length shown above, marked "verify": the project has no manual
that settles it for every post. A machine can instead read always the last two digits as the
offset (`T12345` is tool 123, offset 45: "3 + 2"), the last three (`T01001` is tool 1,
"2 + 3"), or the last digit alone (`T12` is station 1, offset 2).

**Feed modes and the speed clamp depend on the G-code system.** `G98`/`G99` (per minute and
per revolution) and `G50 S` in system A, `G94`/`G95` and `G92 S` in system B; `G96`/`G97`
switch constant surface speed on and off in both. Which system a program is read in is a
machine setting — see [machines.md](machines.md#the-fanuc-lathe). The feed and speed
scripts read a turning program by the same rules.

**The multi-pass cycles point at block numbers.** `G70`–`G73` name the first and last block
of the finishing profile with `P` and `Q`, and renumbering rewrites them — see
[transformations.md](transformations.md#renumber-blocks).

**Subprogram calls and returns follow the file.** `M98 P1000` and the other calls
(`G65`, `G66`, `G66.1`, `G72.1`, `G72.2`, `M96`, `M198`, and the bracketed `<NAME>` forms)
name a program, in the control's own way: `M98 P21010` is `O1010` twice, and a program of
five to eight digits is called with `L`. With that, `M99 P30` in a subprogram is rewritten
when the program of the file that calls it is renumbered and calls it alone, and
`M98 P1000 Q30` is followed into `O1000` but its `Q` is listed, not rewritten. When the
program is in another open document, Renumber Blocks lists the references there and
**Update References in Other Documents** writes them — see
[References in other open documents](transformations.md#references-in-other-open-documents).

**The roughing, pecking and threading cycles `G71` to `G76` are written in two blocks, and
are read per block.** The same letter means something else in each: the first `U` of `G71` is
the depth of cut, the second the finishing allowance. The inspector's table and the hover say
*block 1 of 2* or *block 2 of 2* and give every word the meaning it has in that block; gEdit
tells the blocks apart by their words (`P` and `Q` make a `G71` block the second one), also for
a second block written alone, when the first block's values are set in the machine's parameters.
In `G76` the same letter `P` differs by block: the `P` of the first block packs three two-digit
numbers (finishing passes, chamfer, tool angle, `P010060`) and is a count, shown as written and
never converted; the thread height `P` of the second block is read in least increments, as a
radius and with no decimal point, like `Q` (`G76 P1500` is 1.5 mm on a metric IS-B machine; without
a machine it has no value). Both are values of the cycle, so the scripts leave them as written.
The reading is in [the Numbers table](machines.md#the-numbers-table).
Edit Cycle still refuses a two-block cycle ([templates.md](templates.md#edit-cycle)).

**The turret mirror and the coordinate rotation are two things.** `G68`/`G69` (mirror image
for the second turret) and `G68.1`/`G69.1` (coordinate rotation) are separate groups on the
lathe: a `G69` does not end a `G68.1` rotation in the state panel, and address arithmetic keeps
leaving the blocks under a rotation alone until `G69.1`.

**Thread leads are protected, whichever system the file is read in.** In `G32`, `G33` and
`G76`, in the tapping cycles `G84` and `G88`, and in `G92` (system A) or `G78` (system B),
the `F` word is a lead rather than a feed rate. The hover says so, and the scaling script
refuses those blocks and reports them; scaling one cuts a different thread. The refusal
does not depend on gEdit having picked the right G-code system: a `G78` is left alone in
system A too, and a `G92 … F` in system B, where it sets the coordinate system — in both
cases the results panel says the code means a threading cycle somewhere else and asks you
to check the block. The same holds for `G74`, which pecks a face on a lathe and taps a
left-hand thread on a mill.

**A speed clamp is not a speed.** `G50 S` (system A) and `G92 S` (system B) give the
highest spindle speed a `G96` program may reach. gEdit reads the `S` of either block as a
clamp in either system rather than as a speed to scale, and the scaling script leaves it
alone unless you tell it to scale the limits as well, because raising the clamp of a
constant-surface-speed program is what lets the spindle run away as the diameter falls.

**Distance is absolute unless the program says otherwise.** System A has no `G90`/`G91` pair
— those numbers are cycles there — so a system A program is read as absolute, with `U` and
`W` as the incremental words. System B has both, and gEdit does not assume which is in force
until the program names one. Whether `U` and `W` move incrementally on your machine, and
whether `V` and `H` do too on a lathe with a Y axis, is a machine choice as well
([machines.md](machines.md#the-fanuc-lathe)); by default `U` and `W` do.

**X is a diameter, and the G-code system is a machine setting.** Both of those belong to the
control rather than the file: [machines.md](machines.md#the-fanuc-lathe).

## The Mazak series T turning profile

*Mazak EIA/ISO, G-code series T (turning)*, `Mazak T` in the status bar, is for **EIA/ISO
turning programs** of a Mazak that uses the turning list of G codes. It is a child of the
Fanuc lathe profile: comments, block numbers, map and cleanups work as for the Fanuc lathe
unless this section says otherwise. Mazatrol conversational programs are not covered.

**Is your machine series T?** Mazak controls have two lists of G codes, and the machine is set to
one of them (parameter `F30`: 1 is series T, 0 is series M). The program does not say which one it
was written for.

| Machine | List | Dialect in gEdit |
|---|---|---|
| **Integrex IV** with the Matrix control | series T | this one |
| **Integrex e-series** | series M | not this one. *Mazak EIA/ISO milling* names the turning cycles of series M, but does not work with them, and it does not know that `M3` and `M203` turn other spindles there |
| Machining centres | series M | [Mazak EIA/ISO milling](#the-mazak-eiaiso-milling-profile) |
| **Integrex j-series** | either: look up `F30` | this one when it is 1 |
| Any other Mazak | look up `F30` | |

**Never open a series T program as *Mazak EIA/ISO milling*.** The same numbers mean something
else there: `G76` cuts a thread here and bores there, `G88` taps from the side here and bores
there, and `G99` is feed per revolution here and the return level of a hole there. Scale Feed
Rates would then change the lead of a thread without a word.

This is a **first version**. Its facts come from the EIA/ISO programming manual of the Matrix
control (H740PB0031E), not from a class book and not from a machine. **Nothing was tried on a
machine or on a real program.** Check what gEdit tells you, and what it writes, against your own
control.

**How it is chosen.** Automatically only when the program has a line that only series T
writes ([the list](#which-dialect-a-file-gets)). A plain turning program carries no such line, and
`G109 L1` alone is none: it opens as **Fanuc (ISO) lathe**, and nothing in it can tell gEdit otherwise. Click the dialect in
the status bar and choose this one, or choose a
[machine](machines.md#mazak-series-t-turning) of this dialect. gEdit remembers it for the file.

**What the program writes.**

- **`X` is a diameter**, `U`, `W`, `V` and `H` are increments of `X`, `Z`, `Y` and `C`. `I`, `K`
  and `R` are radius values.
- **Upper turret:** the `T` words in front of `M6` change the tool. The first is the tool, the
  second the next one, `D` the offset, which the Tool List shows with the tool: `T001T002M6 D001`. `T000` as the second fetches none.
- **Lower turret:** the `T` word alone, tool and offset: `T0101`, or `T001001` on a machine set to
  three and three digits.
- **Two turrets in one file:** `G109 L1` starts the part of the upper turret, `G109 L2` that of the
  lower one, and each part has its own `M30`. Lines above the first `G109` are for both.
- **Three spindles share the word `S`:** `M3` starts the turning spindle, `M203` the milling
  spindle, `M303` the second turning spindle.
- **Subprograms:** `M98 P…` calls a program, all digits of `P` are its number and `L` repeats it;
  `M98 Q…` goes to a block of the same program. `G70`, `G71` and `G72` can take their contour from
  another program with `A`.

**Codes.** gEdit knows 189 codes (7 not verified yet) and 26 addresses for this dialect. The Mazak file adds 65
entries, replaces 67 of the Fanuc lathe and removes 51 that the list of series T does not have
(`G33`, `G68`, `G68.2`, `G77`, `M19`, `M29` among them; a rotation is `G68.5` here). There are 18
[templates](templates.md#what-ships). Every Mazak entry and template is marked *Review pending*.
The manual has no list of the `M` codes: gEdit knows only those that its samples use, and the list
of your machine is the authority.

### What the commands do on Mazak series T

| Command | On these programs |
|---|---|
| Colours, code help, program map, Renumber, the cleanups, Compare, templates | Run |
| **Tool List** | Runs, for both turrets. On a machine with the [two-turret setting](machines.md#mazak-series-t-turning) each turret has rows of its own; without it tool 1 of both turrets is one row |
| **Check Program** | Runs. The part behind the first `M30` is not reported as never run when a `G109` starts it, and a loop number goes up to 127 (`WHILE[…]DO15`). A cut with the spindle stopped is reported only while no spindle runs, and not at all inside the part of a turret, because the other part can start the spindle |
| **Scale Feed Rates** | Runs. The feed or lead of every tap and thread is left as written and listed |
| **Scale Spindle Speeds** | Runs. The speed a tap or a thread runs at is left as written and listed. When the program starts more than one spindle, has a part for each turret, or writes an `S` beside an `M` code gEdit does not know (`S200 M304`), gEdit cannot tell which `S` that is: then it leaves and lists **every** speed the tap or thread could run at. The other speeds are scaled, whichever spindle they belong to. The lines above the first `G109` run before the parts, so a tap or a thread that is written there, or in a subprogram called only from there, keeps the speeds above the `G109` and not those of the parts, unless its cycle is still on when a part begins |
| **Address Arithmetic** | Runs, and leaves the lead of every thread, the feed of every tap and the blocks of the next table |
| **Translate** | Runs on plain turning and drilling. Refuses the blocks of the next table |
| **Mirror** (in Z, for the counter spindle) | Runs on plain turning. Refuses the next table, taps, threads and drilling cycles, a one-line `G71` to `G73` with `I`, `K` or `D` (the manual does not say what they do), a `C` that turns, and a move along `Y` until the machine says how `Y` runs there |
| **Rotate** | Refuses, as on every lathe |
| **Expand Drilling Cycles** | Refuses: no cycle of series T is written out |
| **Extents, Backplot** | Run, and leave out and list the blocks they cannot place. In a file with `G109` that is every move below it |
| **Statistics and Time** | Runs. A dwell under `G99` counts spindle turns and is not estimated. A feed per revolution is not estimated once a second spindle has been started and it is not sure whose speed is in force |

**Taps and threads** are `G84`, `G88`, `G84.2`, `G88.2`, everything under `G63`, and `G32`, `G34`,
`G76`, `G92` and `G1.1`. The lead under `E` is left too.

**Blocks whose positions no command changes**

| Blocks | Why |
|---|---|
| Everything from the first `G109` on | gEdit does not know the zero point of each part. Work on a copy of one part without the `G109` line |
| `G110` to `G111` | The axis words move an axis of the other side |
| `G68.5` to `G69.5`, `G122` to `G123` or `G13.1`, `G12.1` to `G13.1`, `G7.1` (also without a value) to `G7.1` with 0 | Tilted plane, polar positions, polar and cylindrical interpolation |
| `G122.1` to `G123.1`, `G12.1`, `G7.1` or `G69.5` | `X` is a radius there |
| `M902` to `M901`, `M562` to `M563` | The second spindle, and both turrets on one cut |
| `G43.4`, `G43.5`, `G5 P2`, `G7`, `G51.2`, `G114.3` until they end; `G1.1`, `G2.1`, `G3.1`, `G6.1`, `G6.2` | The manual does not say, or gEdit does not read, where these positions are |
| A `B` other than 0, or one with a variable (`B#1`), until the program writes a `B` of 0 | Where `X` and `Z` go then is not stated |
| `G53.5` to `G52.5` | The positions count from the zero point of the MAZATROL set-up data, and every tool change moves it |
| Everything below the first `G52.5`, when a position stands above it | A parameter of the machine (`F114` bit 6) decides which zero points a program starts with, so the positions above and below may count from two. Write `G52.5` before the first position; there it stops nothing |
| `G50` with `X` or `Z`, `G52`, `G10` | They set or change the zero point |
| `G52.5` with a move in the block (`G52.5 G0 X40.`) | The move runs before the zero points change, so `X40.` counts from the ones above it |
| `G234.1`, `G235`, `G236`, `G237.1`, `G70`–`G72` with `A` | Positions of a hole pattern, a contour in another program |

These lines are found above a selection too, except `G50`, `G52` and `G10`: when one of them stands above
the selection, the commands change the selected blocks and do not say which zero point is in force. That
matters for Mirror, which turns the path about that zero.

### Mazak series T: check these by hand

- **The speeds of different spindles.** Scale Spindle Speeds scales them together. When it has scaled
  speeds of more than one spindle, a finding says which they are and names the first `S` of each. In a
  file with two turrets, one tap or thread keeps every speed in the other turret's part.
- **A `G31` without `F`** runs at the feed per minute in force above it, so Scale Feed Rates changes its
  speed together with that feed.
- **The tool list** leaves out the `T` and `S` that `G112` sends to the other turret, the `S`, `F` and `T`
  of a macro call and the program number in `M998 S…`. It names each of these lines below the table.
  Look there for a tool that only a `G112` calls.
- **The feed mode at power-on** is a parameter (`F93`). gEdit assumes `G99`, feed per revolution, so
  a program that relies on `G98` without writing it is read wrongly; a machine can say so.
- **A code gEdit does not know,** such as an `M` code of the machine builder, stops nothing.

## Heidenhain DIN/ISO

*Heidenhain DIN/ISO*, `TNC DIN/ISO` in the status bar, is for the G-code language of the
Heidenhain TNC milling controls (files with the extension `.I`). The same controls also speak
Klartext, which has a [dialect of its own](#what-ships). **This is a first version:** gEdit
reads the program, and every command that changes or computes positions refuses it.

It was written from the German DIN/ISO programming manuals of the TNC 426/430, iTNC 530,
TNC 620 and TNC 640. **Nothing is claimed for the TNC7**, for which no manual was
available. **Nothing was tried on a control, and no real program of this format was
available**: check what you read against your own control.

### How it is chosen

A first line `%NAME G71 *` (`G70` for inch), or the last block with that text
(`N99999999 %NAME G71 *`; the TNC 426 writes six nines), decides for this dialect by
itself. The extension `.i` also counts ([Which dialect a file gets](#which-dialect-a-file-gets)).
Without those two lines, gEdit needs other signs, such as a label `G98 L4` or a cycle with
`Q` words; a short piece of a program may open as something else. One known limit: in a
piece without the first and the last block, a polar arc written without a sign (`G15 H30`)
looks like an Okuma work coordinate system, and gEdit opens the piece as Okuma. The control
writes the sign (`G15 H+30`). Choose the dialect by hand in that case.

**The same numbers mean other things than on Fanuc.** When a program whose text says it is
DIN/ISO is open under another dialect, the cleanups and the scripts that replace text refuse
it, name the line and offer **Change Dialect…**. A short piece of a Fanuc program without its
`O…` line, open as DIN/ISO, is refused the same way when it has a block no TNC writes:
`G54.1 P…`, `#100=…`, `M98 P1234`, `G43 H1`, or `G28` with a value (`G28 U0`, `G28 Z0.`). A
piece without such a block is not told apart; set the right dialect before you change it, or
read the code help. The codes that would hurt a Fanuc reader most:

| Code | On Fanuc | On Heidenhain DIN/ISO |
|---|---|---|
| `G28` | reference point return | **mirror** |
| `G54` | work offset 1 | **shifts the datum** by the values in the block |
| `G53` | machine coordinates | takes a datum shift from a table |
| `G80` | cycle off | **tilts the working plane** |
| `G98` | return to the start level | sets a label (`G98 L4`) |
| `G99` | return to the `R` level | defines a tool |
| `G10` to `G13`, `G15`, `G16` | data setting, polar mode and others | moves in polar coordinates |
| `M98` | subprogram call | treats open contour corners |
| `M99` | return from a subprogram | **calls the cycle** defined last |
| `T` | prepares a tool; `M6` changes it | the `T` block changes the tool itself |

### What works

| | |
|---|---|
| **Reading** | Highlighting, code help, the inspector and the program map |
| **Tool List** | Every `T` call, with its speed, also behind a `/` and as `TOOL CALL "NAME"` in turning mode. The `T` of `G99`, `G51`, `G62` and `M124` is no tool call, so a tool only preselected with `G51` gets no entry; neither is a `T` in the name of a file or a table, in a text, or in an operand of the PLC (`D20: WAIT FOR T10==1`) |
| **Renumber** | Numbers the blocks. The last block keeps its number (`N99999999` with its name), and Results says so. It starts at 10 in steps of 10 and stops above 99999998. Labels carry the jumps, so no number is pointed at |
| **Check Program** | Part of it: program frame (also a missing last block, or one naming another program), words and `M` codes in a block, `M91`/`M92` while `M128` is on, a cycle call with no cycle defined, a modal call (`M89`) left on, spindle, stops, brackets, lower case and others. A check that needs a position or a machine setting does not run |
| **Scale Spindle Speeds** | The `S` of the `T` block and of speed-only blocks. The speed a tapping cycle runs at is left and listed. The angle in `G36 S45` is no speed. Under `M89`, a block with an `R` or `H` word counts as a position, so a speed may be left unscaled, with a finding. A speed is also left, with a finding, in a block that holds text gEdit does not read. When a cycle call follows the call of another program and this program defines no cycle, a finding says that the other program may define a tap |
| **Insert Spaces** | Puts a blank between packed words: `N10G00X+0Y+0*`. Names and paths stay in one piece |
| **Text commands** | Compare (also review mode), Remove Comments, Convert Case, Remove Empty Lines, Block Skip, print and search |

**Names and paths.** This format writes many names without quotes: `D26: TABOPEN TNC:\DIR\S500.TAB`,
`G60 P01 S500.I`, `%:TAB: S500`, `D20: APITOOL[0].S500==1`. gEdit reads such a name, a path or an
operand of the PLC as one piece of text. No command changes it: not the `S500` in it, not its
case, and no blank goes into it. Compare takes `T1.TAB` and `T01.TAB` for two names.

gEdit does not know every kind of block. In a block with words it does not read, one of them may
be a name; Scale Spindle Speeds, Insert Spaces and Convert Case then leave the whole block as
written and list it in Results, and the Tool List leaves its `S` and `F` out and says so. A block
that begins with letters gEdit does not know (`ABC S500`) is such a block as a whole: nothing behind
these letters is a speed, a feed, a tool or a position, in the commands, the hover and the colours.

gEdit has **no machine configuration** for this dialect: nothing about the reading of numbers
needs to be set, as a number without a decimal point is whole millimetres (or degrees).

### What refuses, and why

**Translate, Rotate, Mirror, Address Arithmetic, Expand Drilling Cycles, Scale Feed Rates,
Extents, Statistics and Time and the Backplot** refuse the whole program with one sentence:

> gEdit does not yet read the positions of programs for Heidenhain DIN/ISO.

This is deliberate. In this language `G90` and `G91` act from where they stand, so one block
can mix both; a circle centre stands in a block of its own and stays in force; `R` and `H`
are polar words under some codes; and several arcs take their direction from the last one. A
command that read such a block the Fanuc or Klartext way would write a result that looks
right and is wrong. The hover and the inspector therefore say nothing about the point an axis
word leads to. The inspector does name machine coordinates (`M91`, `M92`) where the block has them.

Two cleanups refuse for another reason: **Remove Block Numbers** (the control wants every block
numbered) and **Remove Spaces** (Klartext words and cycle names inside a block need theirs).
A script of yours that lists dialects in `profiles` needs `heidenhain-iso` added to be offered
([Scripts](scripts.md)).

### Code help and cycles

gEdit knows about 423 codes and 106 addresses for this dialect. The 47 cycles that
Klartext also has (from `G200` on with the same number, the contour cycles 20 to 25 as `G120`
to `G125`) have the same words as there, each checked against a manual page of its cycle.
The turning, dressing and grinding cycles (`G800` to `G1033`) have their words from the cycle manual of the
TNC 640, and so have the contour cycles (`G271` to `G276`), the gears (`G285` to `G287`), turning by
interpolation (`G291`, `G292`), the probing cycles (`G400` to `G485`, `G1410` to `G1420`) and the camera cycles
`G600` and `G601`: what they set, and which word decides when a datum becomes active. Two of the probing
cycles are in other manuals: `G440` in one of the iTNC 530, `G485` in the measuring cycle manual of the
TNC 640. 10 entries are not checked and the hover leaves
them out, `D25` and `FMAXT` among them. Every entry is marked *review pending*. Where a code
differs between the control generations, one help text covers them.

A cycle definition may stand in one block that ends in `*`, on lines joined by `~`, or on a
first line followed by one `Q` line each. gEdit reads all three as one block for the hover,
the inspector and the tool list. **Edit Cycle** changes values that are written; it does not
add or remove a parameter and does not insert a new cycle in this dialect yet, because the
manuals do not say how a file writes such a definition. It has no form for the point patterns
(`G220`, `G221`, `G224`), the contour data `G120`, `G270` and `G271`, the gear `G285`, `G247`, `G800` and the probing cycles, and a comment
line between two value lines hides the values below it.

There are seven **templates**, for drilling, reaming, tapping and bore milling (`G200`, `G201`, `G203`,
`G205` to `G208`). Each writes the definition as one block on one line, as the manual of the TNC 426
and TNC 430 prints it, and a position with `M99` that calls it. No manual shows whether a newer control
takes this line without the name of the cycle: try it on the control or a programming station first.

### Heidenhain DIN/ISO: not read yet

Check these by hand.

- **Labels are not checked.** A call of a label that is not there, a label set twice and a
  call of `L0` are not reported.
- **Jumps by `D09` to `D12`** are not followed or checked.
- **Block skip.** `/` is read before or behind the block number; the manuals do not say which
  place the control takes. Check what Insert Block Skip writes.
- **`M` codes on an older control.** gEdit allows four in a block, as the TNC 640 does. An
  iTNC 530 takes two (a TNC 426/430 probably too), and three are not reported there.
- **Part counter.** gEdit knows `INC`, `RESET`, `TARGET` and `REPEAT` behind `FUNCTION COUNT`. The
  two softkeys that set the counter to a value and add a value to it have no word in the manuals,
  so such a block is not read.
- **`SQ` without a blank.** Behind `=` or a sign of a calculation (`Q3=SQ10+SQ20`) `SQ` is read as
  the square. Elsewhere it is a speed given by a Q parameter (`T4 G17 SQ5`): empty in the tool
  list, and Scale Spindle Speeds leaves it with a finding. The manuals do not say whether the
  control takes the square without a blank.
- **Turning mode.** `FUNCTION MODE TURN`, `FUNCTION MODE MILL` and `FUNCTION TURNDATA` are not read.
  A cutting speed (`VC:100`) and a speed limit there, or the speeds inside a cycle (`Q427`), are
  neither scaled nor listed.
- **Capital and small letters in names.** No manual says whether the control tells them apart in
  the names of files, tables and labels, so gEdit never changes them.
- **A label call without a count** (`L1` in place of `L1,0`) is printed in no manual. gEdit reads it
  as a call.
- **A blank behind the `%`** (`% PART G71`) is printed in no manual either. gEdit reads the block as the
  first one of the program.
- **Decimals of a scaled speed.** Half of `S3000,5` is written as `S1500,` with the comma but nothing
  behind it. Whether the control reads that is not known; run the command with two decimals, or
  correct it by hand.
- **Feed in inch programs.** The control counts `F` in tenths of an inch per minute, so the inspector, the
  hover text and the calculator show `F100` under `G70` as 10 inch/min (Klartext programs in inch too).
  `FU` and `FZ` are in inch. **Two commands still take `F100` as 100 inch/min there:** the time estimate
  comes out too short, and the limits of Scale Feed Rates are compared with, and written as, the number
  behind `F`. For a limit of 20 inch/min enter 200. No manual we found says what the feed of a cycle (`Q206`) counts in an
  inch program, so it has no unit. A block that moves only rotary axes has a feed in degrees per minute,
  which gEdit does not show.
- **After `G79:G01 X+3 F500`** the inspector shows `G01` as still in force, and after `G73` it still shows the
  radius compensation, which `G73` ends. Check Program reads `G73` correctly.
- **A tool call while `M128` is on** is not reported, although the control wants `M128` off first.
- **Templates** ship for seven drilling and tapping cycles only; there is no program start.

## Fagor CNC 8065 and 8070

*Fagor CNC 8065/8070, milling*, `Fagor` in the status bar, is for milling programs in the text
language of the Fagor CNC 8065 and 8070: G codes with `#` statements, `$` words and variables
between them. **This is a first version:** gEdit reads the program, helps with the codes, lists the
tools, numbers and cleans up. Every command that changes or computes positions, feeds or speeds
refuses it.

It was written from the programming manual of the CNC 8065 (Ref. 1309) and four older manuals of
the CNC 8070. **Nothing was tried on a control, and no real program was available**: check what
you read against your own control.

- **The 8070.** No programming manual of it was available. Its quick reference, its cycle manual, its
  error list and its examples show the same codes, the same `#`, `$` and `V.` forms and the same
  block rules. It has fewer functions, and gEdit does not say which ones are missing.
- **The 8055 language is not covered.** An 8065 can be switched to it. It is another language, and
  gEdit reads such a program wrongly.
- **Lathe programs are not covered.** The same cycle numbers mean other cycles there.

### How it is chosen

gEdit chooses this dialect by itself when the program has one of these forms, which no other dialect
writes:

| Form | Example |
|---|---|
| A flow word | `$IF P1>2`, `$GOTO N90`, `$ENDFOR` |
| A `#` statement with a name | `#MSG ["READY"]`, `#CS ON [1]`, `#COMMENT BEGIN` |
| A local subroutine | `%L HOLES` |
| A variable | `V.A.ORGT[1].X`, `V.P.DEPTH` |
| A work offset or a radius by number | `G159=7`, `G263=10` |
| A spindle behind an M code | `M3.S1` |

**A plain program has none of them.** A program from a CAM system with G codes, `T` and `M6` only
looks like Fanuc or Sinumerik and opens as one of the two: **set the dialect by hand**. gEdit
remembers the choice for that file. No file extension belongs to this dialect; for a folder that holds
only such programs, a [profile of your own](profiles.md#when-your-profile-is-used) can name the
folder.

**The same numbers mean other things than on Fanuc.** When a program with one of the forms above is
open under another dialect, the cleanups and the scripts that replace text refuse it, name the line
and offer **Change Dialect…**.

| Code | On Fanuc | On Fagor |
|---|---|---|
| `G10` | data setting | ends the mirror image; `G11` to `G14` switch it on |
| `G20` | inch | chooses the axes of the plane |
| `G30` | second reference point | sets the origin for polar moves |
| `G53` | machine coordinates, for its block | ends the work offset and stays in force |
| `G73` | peck drilling | **rotates the coordinates** |
| `G74` | left-hand tapping | runs to the reference points |
| `G81` to `G88` | `Z` is the depth, `R` the reference plane | **`Z` is the reference plane, `I` the depth** |
| `G83` | `Q` is the peck | `I` is the peck, `J` the number of pecks |
| `G92` | sets the coordinates | the same, and it stays after `M30` |

### What works

| | |
|---|---|
| **Reading** | Colouring, code help, the inspector and the program map (the parts that start with `%`, comments and messages, `[NAME]` labels, calls, stops and ends) |
| **Tool List** | The `T` of the `M6` block, or the last `T` before it, with feed and speed. It reads each line where it stands and does not follow a stored text (`"NAME"`), a part called with `LL` or `#CALL`, or `#ROTATEMZ`; where one of them can change the tool, one row in the results says so. About a called file (`L NAME`) it says nothing. The words behind `#PCALL`, `#MCALL`, `#PROBE` and `G180` to `G189`, and the point numbers of `G160` to `G165`, are no tool, no feed and no speed, and the `S` of `M19` and the `S` behind `G72`, `G74`, `G112`, `G130`, `G132` and `G174` is no speed. An `S` in front of these `G` functions is the spindle speed, and so is an `S` beside `G92`. The `S` in a block with `G192` is the speed limit: the list leaves it out and says so, also when a speed stands in front of `G192`. A spindle word with a number beside `M19` (`M19 S1=45`) is an angle too: the list leaves it out and says so |
| **Renumber** | Numbers the blocks and changes the numbers behind `$GOTO`, `#ABORT` and in `#RPT [N30,N40]` with them. See [below](#fagor-block-numbers) |
| **Remove Block Numbers** | Removes the numbers and keeps every one that a jump, a repeat or `#ABORT` names. A number with a colon (`N90:`) goes too when nothing names it |
| **Check Program** | Part of it: `$` words in pairs, `#COMMENT BEGIN` and `END` in pairs, jump targets (a target of `$GOTO` or `#ABORT` needs its colon; a target of `#ABORT` whose number stands in two parts of the file is a note), a part called with `LL` that the file does not have, brackets, the program frame, words in a block, spindle, stops and others. A missing `M30` is not reported, because the control does not need it. Checks that need a position or a machine setting do not run |
| **Insert Spaces** | Puts a blank between packed words. Names, paths, texts, `NR3` and `M3.S1` stay in one piece |
| **Remove Comments** | `(…)`, `; …` and whole comments from `#COMMENT BEGIN` to `#COMMENT END`. Texts in quotes stay |
| **Convert Case** | Changes the code. Labels, variables with a name (also in `X[V.P.Len]`), names, paths, texts and a bracket that stands on its own (`$IF [V.P.Len>P1]`) stay as written, also while you type. Lower case asks first: the manuals do not say that the control reads it |
| **Edit Cycle** | Changes the words of a cycle. A calculated value (`I[P1*2]`) stays as it is. It does not edit a cycle that shares its block with a move (`G99 G1 X60 Y0 F1000 S2000 M4 G81 Z2 I-20`). That form is valid on the control, but gEdit cannot tell for certain which words belong to the cycle: in `G0 X15 Z25 G81 Z2 I-20` no manual says which `Z` counts. The same goes for a word of the cycle that stands twice or in front of it. Change such a block in the text |
| **Text commands** | Compare (also review mode), Block Skip, Remove Empty Lines, print and search |

**A comment over several lines** (`#COMMENT BEGIN` to `#COMMENT END`) is comment for every command:
no block number, no tool, no upper case while you type.

### Fagor: block numbers

- `N90:` with a colon is a place to jump to, and it may stand beside a plain `N90`. A jump to `N90`
  goes to the one with the colon if there is one. Renumber keeps the colon, and never adds one.
- `[NAME]` labels are not touched.
- Lines inside a comment over several lines get no number.
- **Renumber and Remove Block Numbers refuse a program they cannot be sure of, and name the line:** a
  jump to a calculated number (`$GOTO N[P1]`) or to one of more than nine digits, an `N` in the middle
  of a block (also the `N` of `#PROBE 1`, the number of cutting edges), a program that reads its own
  block numbers (`V.G.BLKN`), a stored text the program uses but does not define, any stored text run
  with `#EXBLK`, and a comment over several lines that is not closed. The same goes for `G66`, `G68` and
  `G69` with the words `S` and `E`, which name blocks on the lathe.
- **`#ABORT` may name a block of another part of the file**, such as `N500:` in front of the `%` line.
  Renumber follows it when the number stands **once** in the whole file. Where the target would not
  stay clear otherwise, it numbers the parts in one run, without starting over at each `%`; a message
  says so. When the number stands more than once, Renumber refuses and names the line,
  also when one of the two stands in the same part as the `#ABORT`: no manual says which one the
  control takes. Only when the number has its colon in the same part and stands without one in the
  others is it clear, because the target needs the colon. The same goes for one other part that has
  the number once with its colon and once without. A run on a selection is refused when the number
  would stand twice after it, also when neither the `#ABORT` nor its target is selected. Remove Block
  Numbers keeps the target.
- When only a part is selected, the jumps in the whole program are looked at.

Example. Before and after Renumber:

```text
N1 G90 G71            N10 G90 G71
N2: G1 X10 F500       N20: G1 X10 F500
N5 G1 X20             N30 G1 X20
N7 $IF P1<5 $GOTO N2  N40 $IF P1<5 $GOTO N20
N9 M30                N50 M30
```

### Fagor: what refuses, and why

**Translate, Rotate, Mirror, Address Arithmetic, Expand Drilling Cycles, Scale Feed Rates, Extents,
Statistics and Time and the Backplot** refuse the whole program with one sentence:

> gEdit does not yet read the positions of programs for Fagor CNC 8065/8070, milling.

**Scale Spindle Speeds** refuses too:

> gEdit does not yet read the spindle speeds of programs for Fagor CNC 8065/8070, milling.

This is deliberate. In a cycle `Z` is the reference plane and `I` the depth, `I` has several other
meanings, a mirror image may be on from an earlier program, and what `G90` or `G71` is without a word
in the program is a setting of the machine. `F` can be a time, and with `G63` it gives the pitch of the
thread together with `S`; `S` can be an angle, a factor, a point number or a value handed to a
subroutine. A command that guessed would write a result that looks right and is wrong.

**Remove Spaces** refuses because `LL HOLES` and `#CS ON` need their blank.

### Fagor: code help

gEdit knows 344 codes: the G and M codes, the `#` statements, the `$` words and the functions of
formulas, and 26 addresses. Every entry is marked *review pending*.

- **The words of the drilling, pocket and pattern cycles** (`G81` to `G88`, `G160` to `G165`) **come
  from manuals of the CNC 8070**; the 8065 manual names these cycles and refers to a cycle manual we do
  not have. The help text of each cycle says so.
- **The hole patterns on a circle** (`G163` to `G165`): `X` and `Y` go from the first point to the centre,
  with their sign, like the `I` and `J` of an arc. Points to leave out are written `4` or `10.013`, the
  points 10 to 13, always with three digits behind the point.
- **`G210`, `G211` and `G212`** (bore and thread milling) have a name only. **`#PROBE`** has a
  description of each cycle by its number, also from a manual of the CNC 8070, and no form.
- **`G84`** (tapping) has no word for the pitch: it works with the `F` and the `S` in force.
- `G180` to `G189` and `G380` to `G399` call subroutines of the machine builder. gEdit cannot know what
  they do.

There are eight **templates**, for `G81` to `G88`: the position with `F` and `S`, the cycle in the next block,
and `G80`. Their words come from the CNC 8070 too; the text of each says so. There is no program start
and no machine configuration for this dialect.

### Fagor: not read yet

Check these by hand.

- **Several channels.** `#MEET`, `#WAIT` and `#SIGNAL` have help, but gEdit does not compare the waits
  of two files.
- **Called programs.** `L`, `LL`, `#CALL`, `#PCALL`, `#MCALL` and `#EXEC` are read as calls and not
  followed. `LL NAME` without a part `%L NAME` in the file is an error in Check Program. `L`, `#CALL`,
  `#PCALL` and `#MCALL` may name a file, so nothing is said about them.
- **Stored texts** (`#DEF "NAME"="…"`) are not put in place, so a tool, a stop or an end in one is not
  seen. The Tool List says in one row that such a text, a called part or `#ROTATEMZ` can change the
  tool. Check Program takes the spindle and the other states as not known from there on, and says
  nothing about them until the program sets them again; a part whose last line may hold the end is not
  reported as a part without an end.
- **A part called with `#MCALL`** runs again after every move. Check Program counts only the line of
  the call, so a finding on the moves below it can be wrong when the part starts the spindle.
- **A drilling cycle that a called part switches off** (`G80` in the part) still counts as on behind the
  call.
- **The speed shown by the hover and the inspector.** Which spindle is the main one at the start is a
  setting of the machine that gEdit does not know. So `S1=1500` or a plain `S1500` is shown as the speed
  as long as one spindle alone has a speed. As soon as a second one has (`S1=1500` and `S2=300`, or
  `S800` and `S1=1500`), no speed is shown. After `#MASTER S2` only the words of that spindle count, and
  no speed is shown until the next one.
- **The spindle check** follows each spindle by its name. `M3` starts the spindle whose `S` stands in the
  block (`S1=1500 M3`), else the main one. `M5` and a tool change count for the spindle that turns, also
  when `M3.S1` started it. With two spindles that turn, a plain `M5` or a tool change stops one of them, and
  gEdit does not know which: it says nothing while one of them may still turn, nor after a stored text.

## The Okuma OSP lathe profile

For turning programs of the kind CAM posts write for OSP lathe controls: moves, feeds and
speeds, turret tool changes, the threading, grooving and tapping cycles, the C axis and the
driven-tool cycles, comments, sequence names, block skip, `CALL`/`RTS` subprograms,
`GOTO`/`IF` and the `V` variables.

**Sequence numbers can be names.** `N12` is a sequence number; `NLAP1` or `NT01` is a
sequence *name*, a label a jump or a LAP call can point at. Both have to be followed by a
space or a tab, and leading zeros count: `N0123` and `N123` are two different blocks. The
program map lists every name, renumbering leaves names alone, and the highlighting colours
them like section headings. **Remove Spaces keeps the space after a sequence number or
name**, which the control needs; what else it keeps, and why a packed program needs
checking, is in [transformations.md](transformations.md#remove-spaces).

**Program names.** `CALL` and the program lines read a name of up to 16 characters: the `O`
and then letters and digits (`CALL OSUBPROGRAM12`), or the `O` and then digits only (`O1234`).
A name that starts with digits and goes on with letters (`O1000ABC`) is not a program name.
The control itself takes four characters unless an option allows longer subprogram names.

**Block skip** is a `/` at the very start of the block or directly after the sequence
number. The control has no numbered skip levels.

**The tool word.** A `T` word has four digits — station and offset, `T0303` — or six, with
the nose-radius set in front: `T010203` is set 01, station 02, offset 03. The program map,
`F7` and the hover read it that way. A `T` inside a cycle block (`G71`–`G78`, `G180`–`G189`)
only switches the offset used at the cycle's end point, and station `00` is read as no tool;
neither is a tool change. Every other `T` word is an entry of its own — a repeat of the same
station or a change of its offset included — because in CAM output each one starts a new
operation, even when the turret does not move for it.

That is the split for two-digit offsets, which a lathe with up to 99 offsets has. A machine
with 200 or more offsets writes the offset with three digits, and `T2000` is then station 2,
not tool 20: choose *Three-digit offsets* in the machine's *Tool word* setting
([machines.md](machines.md#okuma-the-unit-system-scales-every-number)). Under that reading a
word has three, four, five or seven digits (`T100`, `T2000`, `T12345`, `T0102003`); a
six-digit word fits neither split and is not read as a tool change; Check Program warns about
such a word in its *Tool word* check.

**The tool words of a lathe with a tool changer.** Such a machine (MacTurn and Multus, for
example) calls most tools with words of its own. gEdit reads them like this in the program
map, `F7`, the tool list, Check Program and the time estimate:

| Written | Read as |
|---|---|
| `TL=050607` | a call of tool 6 with offset 7 (nose radius set 5 in front). With *Three-digit offsets* the six digits are tool and offset: `TL=012112` is tool 12 with offset 112 |
| `TD=010005 M423` (or `M323`, `M421`, `M321`) | a call of tool 5; the digits in front of the last four are the posture (a stored tool angle) |
| `TD=010005` alone in its block | a call of tool 5 too (see below) |
| `TS=010005` | a call of tool 5, which is in the turret already |
| `TDG=`, `TG=`, `TSG=` | a call of a tool **group**. The control chooses the tool, so the program map shows the word as written and the tool list warns that it cannot name the tool |
| `MT=0501`, and `TG=` or `TDG=` beside `MT=1` | only prepares the next tool; no call |
| `TD=0` | gives the mounted tool back. What stands behind it, up to the next call, is in no tool's row, and the tool list says so |
| `M06`, `M321`, `M421` alone, `MTM=`, `MTS=`, `MG=`, `MGS=`, `TC=1`, `TDS=`, `OF=` | no call |

A blank beside the `=` changes nothing: `TD= 010005` and `TL = 050607` are the same calls. A
value with a decimal point (`TD=12.5`) is a variable of your program and calls no tool.

Six things to know:

- **`TL=` has six digits on both kinds of machine**, so gEdit cannot see from the program how
  they are split. Without a machine it reads two digits each, as for a `T` word:
  `TL=012112` is then tool 21, not tool 12. If your machine has 200 or more offsets, choose
  *Three-digit offsets* in its [*Tool word* setting](machines.md#okuma-the-unit-system-scales-every-number).
  The tool list says once, at the first `TL=`, that it assumed two digits; with the setting on the
  machine it says nothing.
- **Two of these words in one block** (`TL=050607 TDG=010012`): no manual says which one the control
  takes. gEdit takes the first number, and the tool list says so.
- **A number gEdit cannot split or read** (`TL=12012` with two-digit offsets, `TL=V5`) is a call
  of an unknown tool: the tool list warns, and no other tool gets its feeds and speeds. **Tool 0
  is no call and gets no warning**, as for a `T` word. With *Three-digit offsets* that is also a
  `TL=` whose tool digits are all zero, such as `TL=0607` or `TL=000607`; the feeds behind it
  stay with the tool before. So choose that setting only if your machine writes three digits.
- **`TD=` alone in its block counts as a call**, although the manuals disagree. One page of the
  operation manual says the control stops with an alarm; its examples turn the turret with such
  a block. gEdit counts it, because otherwise the feeds behind it would go to the tool before.
- **`T` and one of these words in one block** (`T0202 TL=050607`): the manuals do not say which
  tool the control takes, and one control stops with an alarm. gEdit does not choose: it is a
  call of an unknown tool, and the tool list warns.
- **`TD=`, `TDG=` or `TG=` beside a magazine word** is not counted as a call, also when `M423`
  stands in the block. Magazine words are `MTM=` and `MTS=` with any value, and `MT=` with one
  or two digits (the turret alone, `MT=1`). The manual of the tool magazine writes `MTM=0 TD=03`
  to move a tool group in the magazine.

This is read from the control manuals. Nothing was tried on a machine or with a real program
of such a lathe.

**Files for the control.** The DNC manual of the OSP-P300 takes file names of at most 16
characters: capital letters and digits, a letter first, and an extension of at most three
characters. A block may have at most 158 characters. gEdit checks neither when you save.

On a two-turret machine the program map, `F7` and the tool list do not tell the turrets
apart: `T0101` after `G13` and after `G14` are both station 1, and the tool list gives them
one row.

**Option words.** A word with an address of two or three letters in front of `=` that the control defines
itself — `TL=050505`, `CL=`, `CP=` — is an address and is coloured like one. Any other name in
front of an `=` is a local variable of the program (`DIA1=50`), and the hover says so.
Option M codes have four digits (`M1292`).

**Numbers depend on the machine's unit system.** An Okuma control can be set to read every
number in micrometres, in hundredths of a millimetre or in millimetres, and **the decimal
point does not change that**: on a control set to 10 µm, `X0.1` is 0.001 mm. That is a
machine setting, and gEdit treats it as one — see
[machines.md](machines.md#okuma-the-unit-system-scales-every-number). Until you choose a
machine, no length, feed, angle or dwell of an Okuma program has a value in gEdit: the
machine item shows the unit system as assumed, and a script that needs a value reports the
word instead of guessing.

**The same numbers mean something else than on a Fanuc lathe.** This is the part to read
twice:

| | Fanuc lathe | Okuma OSP lathe |
|---|---|---|
| `G71`, `G72` | roughing cycles | multi-pass **thread** cycles; `F` is the lead |
| `G75`, `G76` | grooving and threading cycles | a chamfer or corner round at the end of the `G01` move in the same block |
| `G80`–`G88` | the drilling cycles, and `G80`, which cancels them | LAP: the definition of a finished shape and its automatic roughing and finishing |
| Drilling with a driven tool | `G83`–`G89`, cancelled by `G80` | `G181`–`G189`, cancelled by `G180` |
| `G90`, `G91` | in G-code system A, `G90` is a turning cycle and `U`/`W` move incrementally | absolute and incremental positions; `X` stays a diameter |
| `G20`, `G21` | inch and metric | a home-position return and the return for a tool change; the position is the machine's own (`HP=` says which), so gEdit treats the block as a move to machine positions |
| Dwell | `G04 X`, `U` or `P` | `G04 F`: the time is in `F` |
| `U`, `W` | incremental `X` and `Z` | finish allowances in the cycles; incremental moves are written with `G91` |
| Arc radius | `R` | `L` |
| Subprogram | `M98 P…` / `M99` | `CALL O…` / `RTS`; `MODIN O…` / `MODOUT` repeats one after every move |
| `M98`, `M99` | subprogram call and return | the tailstock quill's pushing force, low and high |
| `G92` | a threading pass (G-code system A) | not assigned |
| Variables | `#100` | `V100`, and names of the program's own such as `DIA1` |
| Work offsets | `G54`–`G59` | none; the program shifts its zero with `G50 X… Z…` |

The code help takes its meanings from this dialect's own database, so where it describes
one of these codes it describes the right-hand column. Where an entry is not verified yet —
optional codes such as `G36`/`G37` and `G142`/`G143` — the hover says the database does not
describe the word rather than borrow the Fanuc meaning. The feed and speed scripts read the same database:

- **A feed can be a time or a lead.** The `F` of `G04` is a dwell, and scaling feeds leaves
  it alone. In the thread cycles (`G31`–`G35`, `G71`, `G72`), the threads along an arc
  (`G112`, `G113`), the tapping cycles (`G77`, `G78`, `G184`, and the synchronized tapping
  codes), the feeds in step with the driven tool (`G36`, `G37`) and the driven-tool thread
  cycles (`G185`–`G188`) the `F` is a lead or a pitch, and it is never scaled. The `F` of
  `G76`, `G84`, `G88` and `G92` is refused and reported, because those numbers cut a thread
  or a tap on a Fanuc lathe.
- **`SB=` is not the main spindle.** It is the speed of the driven tool, switched with
  `M13`, `M14` and `M12`. Scaling spindle speeds leaves it alone and says so, unless you ask
  it to scale other spindles too.
- **`FA=` and `FB=` are feeds of their own**, the feeds after a change of the cutting
  conditions in LAP. Scaling feeds reports them and leaves them as written.
- **`G50 S` is a limit**, the highest speed a constant-cutting-speed program may reach. It
  is left alone unless you tell the script to scale the limits as well.
- **`G84` and `G88` also leave the spindle speed**, like their feed: on the machining
  centres these lathe numbers are a tapping cycle, and the pitch ties the speed to the feed
  there too. Scaling spindle speeds reports and leaves the speed of such a block, and the
  speed in force when it runs, the same way scaling feeds already left its `F`.

See [scripts.md](scripts.md) for the rest of what those scripts refuse.

**Renumbering follows the jumps.** `GOTO N100`, `IF [V1 EQ 5] N100` and a LAP call whose
shape starts at a numbered block name a block by its number, and renumbering rewrites them
under the usual rules
([transformations.md](transformations.md#jumps-and-cycles-that-point-at-a-block-number)).
A jump to a name — `GOTO NLOOP`, `G85 NLAP1` — needs nothing, because names are never
renumbered. Sequence numbers are compared as they are written, so `N0020` and `N20` are two
blocks — see [Numbers or names](transformations.md#numbers-or-names).

**Recognised, but not explained yet.** These are read and coloured correctly, and the code
help either leaves them out or marks them as not verified:

- the synchronization of two-turret machines: `M100` and the other synchronization codes are
  not described, and the `P` word only by name; the turret selection `G13`/`G14` is
  explained;
- the system variables;
- the pick-off spindle codes `G142`/`G143` (not verified); the contour codes
  `G101`–`G103` and the contour arcs on the cylinder surface `G132`/`G133` are explained and
  their `F` is a feed per minute whatever the feed mode; the Y-axis mode and coordinate conversion (`G136`–`G138`, where `X`
  is a radius), the spindle selection `G140`/`G141` and the program coordinate systems
  `G15`/`G16` are explained;
- the G-code macro calls `G172`–`G176` and `G205`–`G214`: the map lists them as calls, and the
  code help has no entry for them (`G161`–`G171` are explained);
- codes that move or turn the coordinate system: the local system `G11`/`G10`, the repeated blocks
  `COPY`/`COPYE`, the slant `G127`/`G126`, the 3D conversion `G303`/`G302`, the B-axis mode
  `G149`/`G148`, the tool offset turned with the B axis `G158`, `G159`/`G160`, the tool centre point
  control `G255`/`G254` and the mirrored X `G105`. The commands leave the positions up to the end of
  each alone. After `G303` or `G302` and after `G105` that is the end of the program: `G302` takes off
  one step of up to three, and the manual does not describe the end of `G105`. After `G171` it
  is the next `G136`, because the code can leave the Y mode on, where `X` is a radius;
- schedule programs (`.SDF`, `PSELECT`).

M-codes the database does not describe are machine functions set up by the builder; they are
never errors.

LAP, the automatic roughing and finishing along a shape (`G80`–`G88`), is explained in the
code help. The map lists the shape's sequence name, and renumbering keeps the calls pointing
at it.

**A line that starts with `$` continues the block above it** — the change of cutting
conditions of a LAP roughing call, a long `CALL`, a thread cycle whose words go on over two
lines. gEdit colours such lines, leaves them alone when renumbering, and the feed, speed and
tool-list scripts read a `$` line as part of the block above it: the lead written on the
`$` line of a `G71` block is left as written and reported like any other thread lead, and a
selection that starts on a `$` line starts inside that block. A code counts from the line
it is written on, so a thread code that stood on a `$` line below the block's `F` would not
cover that `F` — posts write the code on the first line.

**What it cannot tell apart.** A Fanuc system A program saved as `.MIN` opens as Okuma. Its
`G76`, `G84`, `G88` and `G92` blocks are protected — those numbers cut a thread or a tap on
a Fanuc lathe, so their `F` is left alone and reported — but everything else is read with
this control's meanings: a `G71 P… Q…` as a thread cycle, `M98` as the tailstock. A Fanuc
mill program saved as `.MIN` is worse off: its `G74` tapping cycle reads as an Okuma face
grooving cycle, so a feed script scales the tap's pitch. Set the dialect of such a file by
hand.

## The Sinumerik 840D turning profile

For turning programs in the control's own language, as CAM posts write them: moves, feeds
and speeds, tools by number or by name, the drilling, tapping and turning cycles, `MCALL`,
comments, labels, block skip with levels, `MSG`, subprogram calls, `R` parameters and
simple `DEF` variables.

**Comments, strings and brackets.** A comment is `;` to the end of the line. Parentheses are
**not** comments here: they hold the arguments of a call — `CYCLE83(5,0,2,-30,,-8)`,
`MSG("OD ROUGH")`, `L10(1)` — and group expressions. Text in `"` quotes is a string: a `;`
inside `MSG("A;B")` does not start a comment, and a `T` inside `MSG("T1 ROUGH")` is not a
tool change.

**Labels and names.** `LOOP_A:` at the start of a block is a label, and `GOTOF`, `GOTOB` and
`GOTO` jump to it by name. Names the program gives itself — `DEPTH` in `DEF REAL DEPTH`, a
variable called `XNOW`, a label called `NEXT_PASS` — are read as one word, never letter by
letter: `XNOW` is not an `X` word, and the hover and the cleanups treat it that way.

**Main blocks and indexed words.** A colon and a number at the start of a block, `:20 G1 X10`,
is a main block number. To the highlighting, Renumber and the jumps it is a block number
(`GOTOF :20` is a jump to it), and the colon stays when it is renumbered. A word with an
index, `S[2]=500`, `LIMS[2]=1800` or `M[2]=5`, is one word whose index is the spindle: it is
never the main spindle's speed, a clamp of the main spindle or an `M` code. `1.5EX3` is one
number.

**Calls in the program map.** The map lists a call in every form the control knows: `L123`,
a name with arguments (`CONTOUR(1,2)`), `CALL "…"`, `PCALL/path/NAME(…)`, `EXTCALL("…")` with
its target, `ISOCALL`, and a name standing alone in its block — `SUB_PROG`, or `RAHMEN P3`
with a repeat count. The control's own commands are not calls and are left out: `CUT3DCC`,
`ORIVIRT1`, and the procedures `ORIRESET(…)`, `FGROUP(…)`, `WAITS(…)`, `INIT(…)` and
`START(…)`. In the code itself a name that stands alone in its block — a bare `CYCLE800` or
`HOME`, behind at most a block number and a label — is read as a call without arguments
(`CYCLE800` alone is the same as `CYCLE800()`, which ends the swivel); a name among other
words (`G2 X10 Y10 CR15`) stays an unknown mark. A name of letters only and nothing else in the block is also how the
control's own commands are written (`DRIVE`, `CDON`), so such a name is listed only with a
repeat count, or when it has a digit or an underscore in it. A program end on a line that
also carries a label (`LOOP_END: M30`) is listed as the end, with the label in its text.

**The tool word.** The profile assumes a turret, where the `T` word changes the tool on its
own: `T3`, or `T="ROUGH_80"` where the control manages its tools by name. `T0`
deselects the tool and is not a change. `T1=5` is tool 5 for spindle 1, and `T1=0` is not a
change either. `D1` picks the cutting edge of the active tool; it is not a tool change. Which
of the two forms your post writes — a number or a name in quotes — is decided by how the
control manages its tools, not by gEdit: it reads both. A name is compared exactly as it is
written, capitals included, and a name made of digits is still a name: the tool list keeps
`T="007"` apart from tool number 7. Whether `T` alone changes the tool or a machine needs
`M6` as well is set up by the machine builder, and this profile takes the turret answer;
the milling profile takes the other one, see [Milling on
Sinumerik](#milling-on-sinumerik).

**Numbers are read as written.** In the control's own language `X50` and `X50.` are both
50 mm; there is no reading in increments, so the profile has one number reading and a
program has its values with no machine chosen
([machines.md](machines.md#sinumerik-diameter-programming-and-the-rest)). A program written
for the control's ISO mode is Fanuc-style code: read it with a Fanuc profile (set it by
hand if the status bar says Sinumerik), which has the increment readings.

**X is a diameter at the start of a program.** Diameter programming (`DIAMON`) is the
documented default of this turning profile — a decision for turning programs, not the
control's own delivery state. A program's own `DIAMON`, `DIAMOF` and `DIAM90` switch it, and
a control that starts in radius programming is told so with a machine configuration — see
[machines.md](machines.md#sinumerik-diameter-programming-and-the-rest).

**The feed type and the spindle mode are one setting.** On this control `G94`, `G95`, `G96`
and `G97` belong together: `G96` switches on the constant cutting speed **and** feed per
revolution, `G961` the constant cutting speed with feed per minute, `G97` a fixed spindle
speed with feed per revolution and `G971` one with feed per minute, and `G94` or `G95` end a
constant cutting speed. So after `G96 … G95` an `S` is revolutions per minute again, and after
`G94 … G96` an `F` is a feed per revolution. The power-on state a machine configuration can
set is therefore one feed-type code, not a feed mode and a spindle mode.

**The same numbers mean something else than on a Fanuc lathe:**

| | Fanuc lathe | Sinumerik 840D |
|---|---|---|
| `G70`, `G71` | finishing and roughing cycles | inch and millimetres; `G700`/`G710` switch the feed too |
| `G33` | thread cutting in G-code system B, the lead in `F` | thread cutting, the lead in `K` (or `I`); `SF=` is the start angle |
| `G34`, `G35` | – | a thread whose lead grows or shrinks: the lead at the start in `K` (or `I`), and `F` is the change of the lead per revolution |
| `G63` | – | one tapping block with a compensating chuck: `F` has to be the spindle speed times the pitch |
| `G96`, `G97` | the spindle mode | the feed type as well (above) |
| Dwell | `G04 X`, `U` or `P` | `G4 F` in seconds, or `G4 S` in spindle revolutions (`G4 S2=` for spindle 2) |
| Speed limit | `G50 S` or `G92 S` | `LIMS=` with `G96`; `G26 S` and `G25 S` set the upper and lower limit, and with axis words `G25`/`G26` limit the working area instead |
| Arc radius | `R` | `CR=`, or the opening angle `AR=` |
| Subprogram | `M98 P…` / `M99` | `L123` or the program's name, `M17` or `RET` to return |
| Drilling | `G83` … `G80` | `CYCLE83(…)`, made modal with `MCALL` and ended by `MCALL` alone |
| Work offsets | `G54`–`G59` | `G54`–`G57` and more, `G500` switches them off |
| Variables | `#100` | `R100`, `$` system variables, `DEF` names |

**A number in the address names the spindle.** `S3=2500` is a speed for spindle 3,
`M3=3` starts spindle 3 clockwise and `M3=5` stops it, and `SETMS(3)` makes spindle 3 the
master spindle — the one a plain `S` and `M3` are meant for — until `SETMS` on its own
returns to the master spindle the machine is set up with. The hover reads `M3=3` as `M3` for
spindle 3, not as a code `M33`. **gEdit's main spindle is spindle 1**: a plain `S` while
spindle 1 is the master (the default, `SETMS`, or `SETMS(1)`), and `S1=`, are the main
spindle's speed, in the tool list as well as in the feed and speed scripts; `S2=` and a plain
`S` after `SETMS(2)` are another spindle. If a program makes another spindle the default
master before gEdit reads it, tell the project.

**What the feed and speed scripts do with this dialect.** They read it from its own
database:

- the `F` of `G4` is a time, not a feed, and is never scaled; neither is its `S`, which
  counts revolutions;
- the thread lead is never scaled: not the `F` of `G34` and `G35` (the change of the lead),
  not the `F` of a `G63` block, and not in `G33`, `G331`, `G332`, `G335` or `G336`;
- `CYCLE840` stands in a block of its own and, without a spindle encoder, taps with the feed
  in force, which then is the speed times the pitch. So the `F` in force when it runs —
  wherever it was written — is left as written and reported, and so is every `F` written
  while `MCALL CYCLE840(…)` repeats the tap. Scale such a feed by hand if your call takes the
  lead from its own arguments. `CYCLE84` and `CYCLE99` do take the lead from their own
  arguments, and the feed around them is scaled like any other;
- the feeds and speeds among a cycle's arguments — the three feeds of `CYCLE95` and of
  `CYCLE952`, the tapping speed of `CYCLE84` — are listed and left, as are the chamfer and
  corner feeds `FRC=` and `FRCM=`;
- `LIMS=`, `LIMS[2]=`, `G26 S` and `G25 S` are limits, and so is every speed word of a
  `G25`/`G26` block (`G26 S3000 S2=2000`); all of them are left alone unless you tell the
  script to scale the limits as well;
- `SVC=` and `SVC[n]=` are the tool's cutting speed on the master spindle, or on the
  spindle the index names, and follow "Also scale constant surface speeds" the same way a
  plain `S` under `G96` does;
- a speed for another spindle — `S2=`, `S[SPI]=` with the spindle number in a variable, or a
  plain `S` after `SETMS(2)` — is reported and left, because gEdit's main spindle is
  spindle 1 (above) and the script cannot tell which spindle is yours if it differs;
  "Also scale other spindles" scales them with the rest;
- `SF=` is the start angle of a thread and no speed at all.

See [scripts.md](scripts.md) for the rest of what those scripts refuse.

**Renumbering follows the jumps that name a block.** `GOTOF N100` and `GOTOB N40` are
rewritten under the usual rules; `GOTOF LAST_CUT` needs nothing, because a label is a name
and keeps it. `GOTOF:20` and `GOTOB:20`, written without a blank, are followed like `GOTOF :20`: the number behind the colon is rewritten in place, and Remove Block Numbers keeps the `:20` such a jump names.

**Two cleanups to be careful with:**

- **Remove Spaces** is not offered on Sinumerik: names, keywords and addresses of more than
  one letter need their spaces — see [transformations.md](transformations.md#remove-spaces).
- **Remove Comments** keeps the `;$PATH=…` line that the control's transfer format uses to
  file a program in its folder, with the `%_N_…` header, and lists it as kept
  ([transformations.md](transformations.md#remove-comments)).

**Recognised, but not explained yet.** These are read and coloured correctly, and the code
help either leaves them out or marks them as not verified:

- cycles: `CYCLE60`, `CYCLE63`, `CYCLE64` and `CYCLE899` are coloured and listed in the program map as
  calls, with no code help at all (the other cycles gEdit knows, among them `CYCLE93`,
  `CYCLE97`, `CYCLE800`, `CYCLE832`, `CYCLE61`, `CYCLE70`, `CYCLE72`, `CYCLE76`–`CYCLE79`,
  `POCKET3`, `POCKET4`, `SLOT1`, `SLOT2`, `LONGHOLE`, `HOLES1` and `HOLES2`, are explained,
  with their arguments);
- `G942` and `G952`, which the manual only lists;
- `M19`: where an orientation stops is set up on the machine;
- synchronized actions (`WHEN … DO`). The channel commands (`WAITM`, `WAITMC`, `WAITE`,
  `SETM`, `CLEARM`) are explained, and [Channels](channels.md) can check their waits;
- the lines a control's cycle screens write into a program (marked `*RO*` or `*HD*`) get no
  special treatment; CAM output does not usually contain them.

M-codes above 30 are set up by the machine builder and are never errors. Definition files
(`.GUD`, `.DEF`, `.INI`), tool data and archives are not NC programs. gEdit has no
plain-text mode: such a file opens with whichever dialect scores highest, and its colours
and code help mean nothing there.

**Axes with more than one letter, and the machine builder's codes.** A machine builder can add
axes to a Sinumerik control, named by two letters or more (`AA`), and reserve the G codes `G810`
to `G829` for its own use. Neither belongs to the dialect: the control's manual calls for an
equals sign after an address of more than one letter (`AA=90`), and which names and codes a
machine has is for [the machine](machines.md#sinumerik-extra-axes-and-machine-builder-codes) to
say. The colours of such a word therefore do not change with the machine: the colouring belongs
to the dialect, while hover, the inspector, the extents and the number reading follow the
machine. Without the entry, `AA=90` is an assignment, `AA90` an unknown word and a lone `QQ0` a
call, which is what the control's manual says they are.

## The Okuma OSP machining centre profile

For milling programs of the kind CAM posts write for Okuma OSP machining-centre controls. It is
a child of the Okuma lathe profile: the comments, the names, the block numbers and the colouring
are the same. The codes have a database of their own, because many numbers mean something else.
It was written from the OSP-P200M programming manual (2005 and 2011) and tried on three public
programs. It was **not tried on a machine**, and OSP-P300 and newer controls are not covered.

**What the program writes.**

- **Block numbers.** A sequence number or name has up to five characters after the `N`
  (`N46260`, `NSTART`).
- **Tools.** `T` prepares the next tool and takes up to four digits, a tool number only. `M06`
  changes it. The tool of a change is the `T` in the `M06` block, or the last `T` before it; with
  two `T` words the last one counts. `M67`, `M70`, `M71`, `M77`, `M172` and `M177` change the
  tool too (for other spindles, attachments and changes by hand). A `T` without a change gets no
  entry in the program map or the tool list.
- **Work coordinate systems.** `G15 H…` selects one and stays; `G16 H…` uses one for its own
  block only. `H0` is the machine coordinate system, so `G0 G16 H0 Z…` is the usual retract.
- **Variables** are `VC1`…`VC200` (more as an option). The lathe writes `V1`.
- **Hole patterns** (`LAA`, `GRDX`, `GRDY`, `DGRDX`, `DGRDY`, `SQRX`, `SQRY`, `BHC`, `ARC`, with
  `OMIT` and `RSTRT`) and **area milling** (`FMILR`, `FMILF`, `PMIL`, `PMILR`, `RMILO`, `RMILI`)
  are words, and the code help explains them.
- **One-digit feeds.** `F1`–`F9` without a decimal point picks a feed stored on the machine (an
  option of the control), not 1–9 mm/min. `F1.` is 1 mm per minute. Scale Feed leaves these
  words as written and writes no result that would read as one.

**The same numbers mean something else than on a Fanuc mill.**

| | Fanuc mill | Okuma machining centre |
|---|---|---|
| `G53`–`G59` | machine coordinates and work offsets | tool length compensation with `H` (`G56` is Z, `G53` is off) |
| Work offsets | `G54`–`G59`, `G54.1` | `G15 H…`, `G16 H…` |
| `G15`, `G16` | polar coordinates | work coordinate systems (above) |
| `G43`, `G44` | tool length offset | 3D compensation off and on (option) |
| `G68`, `G69` | rotation on and off | tilted plane **off** and **on** |
| `G71` | – | the return height for `M53` |
| Return level after a hole | `G98`, `G99` | `M53` (to the `G71` level), `M54` (to `R`), `M52` |
| `G20`, `G21` | switch inch and metric | only check which unit the machine is set to |
| `G28`, `G49`, `G65` | reference return, offset off, macro call | do not exist; `G30 P…` moves to a fixed position |
| Subprograms | `M98` / `M99` | `CALL O…` / `RTS`, `MODIN O…` / `MODOUT` |
| Variables | `#100` | `VC1` |

`G80` ends a drilling cycle and stops the spindle, unless `G0` or `G1` ended the cycle first.

**Code help.** 617 codes (358 G codes, 207 M codes and 52 words) and 37 templates, all marked
*Review pending*. Many special functions (five-axis, high-speed, turning on the mill) are named
in the manual's tables only; their entries give the name and no words. The macros of the machine
builder (`G300` to `G399`) have entries that say how such a code runs; what it does stands in the
documentation of your machine. So have the macros `G501` to `G580`; the manual says only that a
setting of the machine runs them once or after every move. Fourteen are marked not
verified: `G14`, `G31`, `G33`, `G72`, `G96`, `G147`, `G172`, `G173`, `G178`, `G179`, and `G445`,
`G453`, `G467`, `G469`, whose rows in the manual are hard to read.

### Presets: the unit system of the machine

As on the lathe, the unit system of the machine decides what every number is worth
([machines.md](machines.md#okuma-the-unit-system-scales-every-number)), so no value is computed
until you choose a machine. Four presets ship: **Unit 1 mm** (the assumed default), **Unit
1 µm**, **Unit 10 µm** (metric only) and **The point decides**, where `X50.` is 50 mm and `X50`
is 0.05 mm. Feed and dwell units are set separately on the machine; check them. Without a
machine setting, gEdit assumes plane `G17`, feed per minute `G94` and absolute positions `G90`.

### What the commands do not do on this dialect

The tool list, Check Program, Extents, the Backplot and the scripts run on these programs. Some
blocks are refused or left as written, and a few things are not read correctly. This list is the
current state.

**What the commands take into account.**

| In the program | What happens |
|---|---|
| Positions under `G15 H0` (machine coordinates) | Translate, rotate, mirror and Address arithmetic leave them as written and list the blocks. The blocks after the next `G15 H…` with another number are changed again |
| `G16 H…` with another number than 0 | Its one block is refused: it is in another work coordinate system |
| `G15 H=VC1`, a system chosen by a variable | The variable could be 0, the machine coordinates, so the positions below are left as written (*gEdit cannot tell which work coordinate system G15 (line 4) selects…*) until the next `G15` with a plain number. The travel check compares nothing there. `G16 H=…` does the same for its one block |
| `G71 Z…` with `M53` (return to that level) | The level moves with the drilling cycles that return to it |
| `G60`, or `G0`–`G3` in the block that starts a drilling cycle | The cycle stays in force |
| One-digit feeds, `F1`–`F9` without a point | Scale Feed leaves them as written and writes no result that would read as one. The tool list shows them apart from the feed range (`stored F5`). Statistics and Time does not time a move at one: it counts it as not estimated. Address arithmetic on `F` leaves a stored feed with a row and writes a result that lands on one digit with a point (`F5.`). The hover and the inspector show *A feed stored on the machine* and no rate; the inspector does not edit such a word |
| An `S` after `G297` (a position of the spindle, until `G296`) | Scale Spindle Speed leaves it as written. The tool list keeps it out of the speed range and Check Program does not compare it with the top speed. In the inspector the speed in force stays the last real speed, and the position has a row of its own, *Spindle position* |
| Nested `MODIN`; `G101`–`G110`, `G301`–`G349`, `CALIN` | The blocks count as under a call until the last `MODOUT` (`G100`, `G300`, `CALOUT`) |
| `G501`–`G580` | gEdit cannot see whether your machine runs the macro once or after every move, so it takes the second. The manual names no code that ends it: the blocks count as under a call to the end of the program |
| An `F`, an `S` or a `T` beside a macro code (`G101`–`G120`, `G301`–`G399`, `G501`–`G580`) | It hands a value to the macro. Scale Feed and Scale Spindle Speed leave it as written, and the feed and speed in force stay the last ones of the program |
| An `A`, a `B` or a `C` beside `G301`–`G399` | A value for the macro too, like every word there but `G`, `M`, `N` and `O`. No rotary axis turns to it: the axes stand where they stood before |

**Refused or left.** Translate, rotate and mirror change nothing and list the blocks. Address
arithmetic changes the rest and lists the blocks it left. The text you see is in the second column.

| Blocks | Why |
|---|---|
| Expand Drilling Cycles: every drilling cycle | gEdit has no description of how this cycle moves. None of the cycles of this dialect is written out |
| From `G11`, `G51`, `G62`, `G69` or `COPY` until it is cancelled (`G10`, `G50`, mirror off, `G68`, `COPYE`) | A coordinate rotation, mirror, scaling, polar command or tilted plane is in force |
| From a hole pattern (`LAA`, `BHC`, …) until `G80`, also when `G0` ended the pattern | gEdit does not work out the positions of the pattern (*BHC (line 4) is in force here, …*) |
| A block with `NOEX` and a position or `R`, and what follows it until `G80` | The control reads the block and moves nothing |
| `G147`, the arcs `G172`/`G173`, `G175`–`G174` and the turning mode `G431`–`G430` | gEdit cannot read these positions as positions of the program |
| From `G101`–`G110` to `G100`, from `G301`–`G349` to `G300`, and from `CALIN` to `CALOUT`; everything behind a `G501`–`G580`; `CALL`, `G111`–`G120`, `G350`–`G399`, `M201`–`M210` and from `MODIN` to `MODOUT` | A subprogram or macro call: the called program's positions are not in this document |
| The area milling words `FMILR` … `RMILI`, the thread cycles `G33`, `G178`, `G179` | A cycle whose parameters gEdit has not been told about |
| `G92`, and `G22` with limits | It sets or shifts the coordinate system, or has positions of its own |
| A drilling cycle that writes `U`, `V` or `W`, when the change concerns the axis it runs along | These words can stand for `X`, `Y` and `Z` in a cycle |
| A drilling cycle under `G18` or `G19`, and a `G71` with `X` or `Y` | The tool axis is not certain, or the return level is not on it |
| A selection that holds a drilling cycle or its `G71` but not both | The level and the cycle would be split |
| A selection that starts below `G15 H0`, a hole pattern, an area or a call, before the position is written again | Where the tool stands is not known |
| Mirror, where an arc direction or compensation side it must swap stands in a machine-coordinate block | Write the direction or side again in the block that needs it |

**Read wrongly or not noticed. Check these by hand.**

- A program that writes no `G15` is read as written in work coordinates. The control keeps the
  choice made last, so a machine left in `H0` reads it differently.
- Extents calls the positions under a `G15 H=…` with a variable a coordinate frame of `G15`. They
  are positions in a system gEdit cannot name.
- Statistics and Time takes `S` as 1/min and times a move at feed per revolution (`G95`) with it.
  It does not estimate such a move without an `S`, with an `S` from a variable, with a stored feed
  (`F0` to `F9`), after `G196` (cutting speed) or after `G297` (`S` is an angle). After `G197` or
  `G296` write a new `S`.

## Milling on Sinumerik

**Sinumerik has a milling profile**, *Sinumerik 840D (milling)*, `Sinumerik M` in the status
bar. It is a small child of the turning one: the same comments, strings, block numbers,
labels, cycle calls and highlighting, and the same code database, because it is one Siemens
language on both kinds of machine. It changes what is different about a milling machine:

- **`M6` is the tool change** unless the machine says otherwise. The tool is the `T` word in
  the same block or the last one written before it, in any of the forms the turning profile
  reads (`T3`, `T="DRILL_D8"`, `T1=5`). A `T` word on its own **only preselects** the next
  tool: the program map, `F7` and the tool list show one entry per tool, where the turning
  profile showed a second one for every preselect. `T0`, `T=0` and `T0 M6` put the tool away
  and are no change. The manual leaves the kind of tool change to the machine builder, so
  some milling machines change the tool by `T` alone, with no `M6`. For those, the machine
  has a choice, *Tool change*: [machines.md](machines.md#sinumerik-diameter-programming-and-the-rest).
  A program that never writes `M6` but selects tools with a lone `T` is read that way even
  with no machine.
- **The program starts in the plane `G17` with feed per minute `G94`**, where the turning
  profile starts in `G18` with feed per revolution. Both are machine settings, and a machine
  configuration corrects them ([machines.md](machines.md#sinumerik-diameter-programming-and-the-rest)).
- **`X` is a radius.** Diameter programming is off at the start, and a program's own
  `DIAMON` still switches it on. The Machines page offers the same diameter setting as for
  turning, defaulting to off.
- **Nothing else changes.** Comments, strings, labels, main blocks, the number reading
  ("as written"), the cleanups and the scripts work as described for the turning profile.

**What the code help covers.** The database describes what CAM writes for five-axis and
high-speed milling: `CYCLE800` (swivel), `CYCLE832` (high-speed settings), `TRAORI` and
`TRAFOOF`, `TRANSMIT`, `TRACYL`, `G75` (a fixed-point approach), the `ORI…` orientation words
and the `DYN…` dynamic words, `TRANS`, `ROT`, `SCALE` and `MIRROR` and their additive forms.
The milling cycles `CYCLE61`, `CYCLE72`, `POCKET3`, `POCKET4`, `SLOT1` and `SLOT2`, `CUT3DCC`,
`COMPSURF`, `G601`–`G603`, `G643`–`G645`, the tolerance words `CTOL=` and `OTOL=` and the
rounding distances `ADIS=` and `ADISPOS=` are described too
([below](#codes-added-from-the-control-manuals)), as are the hole patterns `HOLES1`,
`HOLES2` and `CYCLE801`, the spigot, polygon and thread milling cycles, and `G450`, `G451`
and `OFFN`; the feed word `FP=` is not, and is coloured
and listed as a call without code help. The profile lists `A`, `B` and
`C` as axes and as angles, so the scripts read the rotary axes of a five-axis machine in
degrees. `TRAORI` is tool centre point control and not a coordinate frame; `TRAFOOF` ends it
and `TRANSMIT`, `TRACYL` and `TRAANG` too; `CYCLE800` is a tilted plane, which is a frame.

**A mill-turn program stays with the turning profile.** A lathe with a driven tool and a
`Y` axis writes `TRANSMIT`, `TRACYL`, `LIMS=` or `G96`, and a Siemens file is sent to turning
on those words, its `M6` tool changes and `Y` moves included. If you want the milling rules for one
such program, set the dialect by hand.

## Names, texts and keywords that are read as such

A program is full of words that are not codes: the name of a cycle, the name of a program, a
label, a variable, a message. gEdit reads these as what they are, not as unknown marks:

**Heidenhain Klartext.**

- The name of a cycle (`CYCL DEF 207 RIGID TAPPING`), the name after `BEGIN PGM` and `END PGM`,
  the path after `CALL PGM`, and the text of `FN 16:` are **text**. They are coloured as
  text, have no hover and are not counted as unknown. Convert Case leaves them alone: a
  program named `Test` keeps `Test`.
- The colon words `VCONST`, `VC` and `HSC-MODE` are known: `FUNCTION TURNDATA SPIN
  VCONST:ON VC:120` and `CYCL DEF 32.2 HSC-MODE:1 TA0.5` raise no unknown marks.
- `PLANE POINTS P1X+0 P1Y+0 … P3Z+27.5` and the auxiliary points of an FK contour
  (`FC … P1X+70 P1Y+60`) are words with a value, not unknown text. Double-clicking
  `241,781` selects the whole number, decimal comma included.
- **A block that begins with a word gEdit does not know** (`OPEN FILE S500`) is not read: an `S500`
  or `F200` in it may be the name of a file. It has no colour and no help, Scale Spindle Speeds and
  Scale Feed Rates leave it and list it, and the Tool List leaves it out and says so.
  With an axis word in it (`DEF1 X+10`) gEdit does not know where the axis stands behind it, so
  Translate, Rotate and Mirror refuse the program and name the block.
- A `%` in a comment (`; INPUT 50...150 %`) is a percent sign. Klartext has no tape marker,
  so the program check *Tape marker* does not report it.
- An empty `CYCL DEF 19.1`, the one that names no angle, **ends the tilt**, like `19.1` with
  every angle at zero. The control resets the plane this way: the program writes `19.0`
  and a `19.1` with no angle, and the tilt is gone. A `19.0` alone changes nothing.
  Address arithmetic and the extents stop treating the rest of the program as tilted.

```
12 CYCL DEF 19.0 WORKING PLANE
13 CYCL DEF 19.1 B+30
14 L Z+100 R0 FMAX         ; tilted by 30 degrees
15 CYCL DEF 19.0 WORKING PLANE
16 CYCL DEF 19.1            ; no angle: the tilt ends here
17 L Z+100 R0 FMAX         ; not tilted
```

**Siemens.**

- The target of a jump (`GOTOF SKIPSIM`, `GOTOB LOOP_A`, `GOTO NEXT_PASS`) is a **label**.
  The name behind `DEF` (`DEF INT COUNTER`, `DEF REAL DEPTH, XNOW`) is a **variable**.
  Neither is an unknown mark. `GOTOF "STEP_"<<COUNTER` builds its target while the
  program runs: the program check *Jump target* does not judge it.
- `SBLOF`, `SBLON`, `DISPLOF` and `DISPLON` (single-block and display control) and
  `NORM`, `KONT`, `KONTC` and `KONTT` (the approach and retract behaviour of tool radius
  compensation, as in `G1 G41 NORM X10 Y10`) are **keywords**, not calls.
- A header written as a comment, `;%_N_SHAFT_12_MPF`, starts the program in the program map.

**Okuma.**

- `CALL OABCD` names a program, whether the name is letters or digits.
- `VTLL` and `VTLD` (the tool length and diameter variables) are variables, as in
  `NOEX VTLL[1]=50 VTLD[1]=8`.
- `NOEX` at the start of a block is a command, not a sequence name (`OEX`), and two such
  blocks do not raise *the label is defined twice*. `DRAW` and `CLEAR` are commands.
- On the lathe, `LD5` and `LK1` in a `G178` or `G179` block are the depth of one cut and the
  back-off of the tap. A local variable with such a name needs its equals sign (`LD=5`).
- On the lathe, the lines between `DEF WORK` and `END` draw the blank for the graphic of the
  control. `PAINTS`, `PS LC` and the other drawing words are read as commands, and the numbers in the
  brackets are sizes of the picture: no command moves or scales them. The tool stands behind the
  blank where it stood before it.

**Fanuc.** Words of free text outside parentheses, such as a message a post writes in the
program (`M797 SPINDLE ONE DONE`), are read as **one** unknown piece after the code, not as
a row of `S`, `P`, `I` words. They are still unknown: the program map and the cleanups do not
treat them as codes, and the *Words in a block* check does not see tool words in them.

What is still not read as a name, and shows as unknown: the machine data words of a Sinumerik
(`GUD` qualifiers, `AA<n>`, `_N<n>`), `WORK`, `PS` and `LC` on the Okuma machining centre, and the text behind
`//` on Siemens.

**The colours follow the same reading.** The syntax colours agree with what gEdit reads
from the same line. In Klartext the name of a cycle, the program name in `BEGIN`/`END PGM` and
the paths of `CALL PGM` and `FN 16:` are one uncoloured piece of text; `VCONST:ON`, `VC:120`, `HSC-MODE:1` and `#5` are one word
each in the colour of other addresses; `R0,5` is a radius. In Fanuc programs free text outside
parentheses (`M797 SPINDLE ONE DONE`) is not coloured as code, and a four-digit G or M code
(`G1900`) is coloured whole. In Okuma programs the target of a `CALL` can be 16 characters,
a block number such as `N10000` is one piece, and a command such as `NOEX` is a command even in
front of a `/`. In Sinumerik programs the name behind `GOTO`, `GOTOF`, `GOTOB` and `GOTOC` has
the colour of a label, `GOTOF:20` is a keyword, a colon and a number, and the names a `DEF`
declares have the colour of a variable. Stacked skip marks (`/1 /3`) are both coloured as skip
marks.

## Codes added from the control manuals

The code help, labels and parameters of these codes come from the manufacturers' manuals for
the four control families. They are written in the project's own words, and every one is marked
inside the project as **not yet reviewed**; gEdit does not show the mark in the
hover, so read them with your manual at hand and tell the project where one is wrong. The codes:

- **Fanuc.** `G5.4`, `G6.2` (NURBS, with the knot and the weight as real numbers), `G29` and
  `G30.1` (read like `G28`/`G30`: positions to go to through a stored intermediate point, listed
  apart by Extents and left alone by address arithmetic), `G41.2`–`G42.6` (five-axis cutter
  compensation; `G41.6`/`G42.6` take the tool direction in `I`, `J`, `K` and a lead angle in
  `Q`), `G43.1`, `G92.1`. On the lathe, `G50.3`, `G68.1` and `G69.1`, and the two-block cycles
  `G71` to `G76` with the words of each block. `G81` on the lathe stays out (it exists there only
  in the Series 15 program format).
- **Sinumerik.** `CYCLE61`, `POCKET3`, `POCKET4` and `SLOT1` with their arguments in call order
  (the feed arguments are labelled, so Scale Feed lists them), and the arguments of `CYCLE93` and
  `CYCLE97`; `G601`–`G603` as their own group (exact-stop criterion), `G643`–`G645`; `CUT3DCC`,
  `CUT3DCCD`, `COMPSURF`; the tolerances `CTOL=` and `OTOL=`; and the channel commands `WAITM`,
  `WAITMC`, `WAITE`, `SETM`, `CLEARM`, `INIT`, `START`. `SLOT1` changed meaning between versions
  of the cycle; the labels say both. Also `SLOT2` (circular slots) and `CYCLE72` (path
  milling along a contour) with their arguments in call order and their feeds labelled, and the
  rounding distances `ADIS=` (for `G641` on path moves) and `ADISPOS=` (the same for `G0`),
  which are lengths, not feeds: Scale Feed leaves them alone. Older versions of the `SLOT2`
  cycle read the milling direction and four finishing arguments differently, and older versions of
  `CYCLE72` retract to a different height; the labels say both. `CYCLE62` names
  `CYCLE72` as a cycle it can give a contour to.
- **Heidenhain Klartext.** Cycles 251, 252, 253, 254, 256 and 257 (milling), the contour cycles
  14 and 21 to 25, the cutting speed `VC`, the points `P1X` to `P3Z`, and labels for the feed of
  the `PLANE` functions and of cycle 19 (*Feed for the tilting move*). Cycle 20 and the pattern
  cycles 220 and 221 are described too.
- **Okuma.** `G93` (inverse-time feed), `G119` (the C-X-Z plane), `G132` and `G133` (contour arcs
  on the cylinder surface), `G313` (turret C) and `M85` (with LAP). `G20` and `G21` are read as
  moves to machine positions (`HP` says which); `G17`, `G18` and `G119` written while radius
  compensation is on are reported as refused in that state.

The motion colours follow: `G132`/`G133` are arcs, `G6.2` is a straight feed move, `G29` and
`G30.1` are rapids. Where the manuals disagree, or say nothing, the entry says less rather than
guess (`G21` claims no motion, `G93` does not convert its `F`).

## What the checks and the arithmetic read from a dialect

The program checks, the extents and address arithmetic ([Scripts](scripts.md)) have no
list of codes of their own: they read the code database and the profile of the dialect. What
the dialects give them:

| | |
|---|---|
| **Fanuc mill** | Which codes start and stop the spindle and which moves are rapid; the states the control refuses a code in (`G28`, `G53` and the drilling cycles under tool centre point control; `G43.4` and `G43.5` while `G68` is on, although a tilted plane (`G68.2`, `G68.3`, `G68.4`) and tool centre point control may run together; `G53.1` outside a tilted plane); `G65` as a program call that hands its arguments over, and a word limit of eight digits. `G15` and `G16` (polar coordinates) are described and count as a frame, like `G51` (scaling), `G51.1` (mirror), `G12.1` (polar interpolation), `G7.1` (cylindrical interpolation) and `G68` (rotation). The drilling cycles `G73`, `G74`, `G76`, `G81` to `G89` carry the `R` plane that a Z shift moves |
| **Fanuc lathe** | The same, except that it has no `G43.4` or `G43.5`; address arithmetic moves the drilling cycles `G83` to `G89` with the shift (their `Z`, and `X` for `G87` to `G89`), and the multiple repetitive cycles by their contour blocks; the `R` of a drilling cycle is a distance from the start level in system A, where it is left as written, and in system B it follows `G90`/`G91` or a machine parameter, so a block with `R` is refused there. The other lathe cycles are refused and listed |
| **Mazak EIA/ISO, series T** | As the Fanuc lathe, with its own list of taps and threads, a limit of four `M` codes in a block, a second part behind `M30` when a `G109` starts it, and a dwell that counts spindle turns under `G99`. What is refused or left is listed [above](#what-the-commands-do-on-mazak-series-t) |
| **Heidenhain DIN/ISO** | Positions are not read, so the commands that need them [refuse](#what-refuses-and-why). Check Program and the tool list read the tool call (`T`, without `M6`), the cycle definitions and their calls (`G79`, `M99`, `M89`), and `M91`/`M92` while `M128` is on |
| **Fagor CNC 8065/8070** | Positions, feeds and speeds are not read, so the commands that need them [refuse](#fagor-what-refuses-and-why). Check Program and the tool list read `T` and `M6`, the ends of a program and of its subroutines, the `$` words and the jump targets |
| **Heidenhain Klartext** | Cycles 200 to 209, 240, 241, 251 to 253, 256 to 258, 262 to 265 and 267 hold `Q203`, the surface, which a Z shift moves; **202** (boring), **208** (bore milling) and **262** (thread milling) are described. The pole `CC` is shifted with an `X` or `Y` shift. `PLANE` needs `MOVE`, `TURN` or `STAY`, and `TOOL CALL` and `M91`/`M92` are refused while `M128` is on. A modal call (`M89`) runs on polar moves (`LP`, `CP`, `CTP`) as well as on `L` moves. The tool axis comes from `TOOL CALL`, which decides the plane. Address arithmetic leaves the absolute points of an FK contour as written and warns. `END PGM` is the closing record and takes no skip mark. Cycle 19 and `PLANE SPATIAL` with all angles zero end the tilted plane for the scripts (a zero tilt turns no axis) |
| **Okuma OSP lathe** | A limit of eight M codes in a block; `G96` and `G97` need `S`; `M110` stands alone; `G140`, `G141`, `G15` and `G16` are refused under constant surface speed or nose-radius compensation, and `G17`, `G18` and `G119` under radius compensation; the LAP shape between `G81` and `G80` is not a cut. No cycle is shifted by address arithmetic |
| **Okuma OSP machining centre** | Two `T` words with a tool change are accepted and there is no limit on the number of `M` codes; the travel check compares the positions under `G15 H0` and in a `G16 H0` block, which are machine coordinates, and not those of another `G16 Hn`; no cycle is written out. What is refused is listed [above](#what-the-commands-do-not-do-on-this-dialect) |
| **Sinumerik 840D** | `CYCLE81` to `CYCLE89` and `CYCLE840` carry `RTP`, `RFP`, `DP` (and `FDEP` of `CYCLE83`) for a Z shift, with the trailing mode arguments described; `CYCLE61`, `POCKET3`, `POCKET4` and `SLOT1` are described but refused by address arithmetic, because their points in the plane are positions of their own; `G290` and `G291` switch the control between its own language and ISO mode; `G75` is refused under radius compensation. The profile assumes absolute positions (`G90`) at the start of a program until a machine says otherwise (see [Machines](machines.md#the-power-on-distance-mode)) |

Where the data is missing the scripts say so, once, and do not flag every line: a code the
database lacks under the move letter makes a block "not reviewed" for the arithmetic and
"not resolved" for the extents.

## Other controls

A program for a control gEdit has no profile for opens with whichever profile scores
highest (usually one of the Fanuc ones), which gets the text, the comments and the block
numbers right and the control-specific codes wrong. Check the dialect in the status bar
before you trust a code description on such a file. Haas, Mazak and Brother milling programs
have [dialects of their own](#the-haas-milling-profile); without a mark of their control they
open as Fanuc, so set the dialect by hand.

**Hurco.** gEdit has no Hurco dialect. Hurco machines read two text formats, and they are not
alike.

- **ISNC** (files `.FNC`) is mostly valid Fanuc and can be opened as Fanuc, with these
  differences among others:
  - A number without a point is read as written: `X50` is 50 mm. The Fanuc default reads it as
    0.050 mm, so choose a [machine](machines.md) of the Fanuc mill with **As written** numbers.
  - An arc centre (`I`, `J`, `K`) or radius (`R`) stays in force for the next arc block. gEdit
    does not know this, so Rotate, Mirror, Address Arithmetic and Extents can get such arcs wrong.
  - A drilling cycle is repeated by `K` or by `L`. gEdit does not read `L`, and reads `K` the
    Fanuc way, which can place the repeated holes differently.
  Some codes mean something else than on Fanuc, above all the five-axis ones, and the code help is
  Fanuc's. Check the result of every command.
- **BNC** (files `.HNC`, with `G70` and `G71` as inch and millimetre codes) must **not** be read as
  Fanuc. Among other differences, under `G90` the centre of an arc is an absolute position, and
  the depth of a drilling cycle is a positive number. The text opens as Fanuc, because most of its
  words look like it, so do not let gEdit transform, scale or compute such a program.

### Sinumerik in ISO mode

A Siemens control can be set to read Fanuc-style code, for the whole program or for a part of it.

**A program that is ISO from start to end** is Fanuc code: read it with the Fanuc mill or the
Fanuc lathe dialect. Which one it opens with depends on what stands in it:

| The program | Opens as |
|---|---|
| Has `G291` alone in its first block and no `G290` anywhere | Fanuc, also in an `.MPF` file |
| Is long, with several tool changes, and has neither code | usually Fanuc |
| Is short, in an `.MPF` file, and has neither code | usually Sinumerik: nothing in the text shows the mode |
| Has a `%_N_…_MPF` header or a `;$PATH=` line | Sinumerik, whatever follows |
| Has `G291` or `G290` alone in any other block | Sinumerik |

Where the status bar says Sinumerik, change it by hand; gEdit remembers it for that file. Then
give the program a [machine](machines.md) of the Fanuc dialect:

- **Numbers: As written.** That is how these controls are set when they are delivered. The Fanuc
  mill default reads `X50` as 0.050 mm.
- **Turning: G-code system B**, unless your control is set to another one. gEdit has no system C.
  Without a machine gEdit picks the system from the text, and a speed limit such as `G92 S3000`
  makes it pick B. Read in system A, the same `G92` is a thread cycle: Check Program then gives
  false warnings, and Scale spindle speeds counts the block as a thread.
- **Comments behind `;`** exist in ISO mode too. The Fanuc dialects know only round brackets and
  read the words behind a `;` as code. Take these comments out, or write them in brackets, before
  you run a command.

**A program that holds both languages** is a Sinumerik program with an ISO part. gEdit reads a
program in one language only: the Siemens part is right and the ISO part is not. `(TOOL 5)` is a
comment there and `G04 X2.` a dwell, and the Sinumerik dialect sees a bracket and a position. So
gEdit works out which lines are the ISO part, and commands that would get it wrong refuse.

**Which lines are the ISO part:**

- The lines behind a `G291` up to the next `G290`.
- The lines above the first `G290`, when no `G291` stands above it and one of these lines shows a
  **mark** that only ISO mode writes (the list is below): the control then started in ISO mode.
  Without a mark these lines are Siemens code, and the commands run.
- With the machine setting **Language at power-on: The control starts in ISO mode** (below): the lines
  of every program from the first one to its first `G290`, without a mark. A program with no `G290` is
  ISO as a whole.
- A `G290` in the first block of a program marks nothing, and neither does one in a program that
  starts with `PROC`.
- `G291` and `G290` count only outside comments and strings. In the ISO part a comment stands in
  round brackets, also with brackets inside it.
- **Behind a block skip** gEdit takes the safe side, because it does not know whether the control
  skips the block: a `/G291` starts an ISO part, and a `/G290` does not end one. The lines behind
  the `/G290` then still count as ISO lines, and commands refuse them, up to the next `G290` without
  a skip. Only where the `/G291` of the part and its `/G290` have the same skip level does the
  `/G290` end it: the control skips both or none.
- A block with nothing but the program end or the return (`M30`, `M02`, `M17`, `M99`, `RET`) means
  the same in both languages. When the ISO part holds nothing else, nothing refuses.
- **Several programs in one file:** a new program (`%_N_…_MPF`, `%_N_…_SPF`, `PROC`, or a tag line
  such as `<PROG_BEGIN_C1>`) ends the ISO part of the one above it. An ISO part never stops a
  command on the lines of another program.

**The marks.** Each of these, above the first `G290`, says that the control started in ISO mode.
Behind a `;` or in a text (`"…"`) it is no mark.

| Mark | Example |
|---|---|
| A comment in round brackets, at the start of a block or behind a plain word | `(TOOL 5)`, `G0 X20. (SLOT)` |
| A program number with `O` at the start of a block | `O0815` |
| A variable with `#` | `#1=5` |
| A dwell written with `X`, `U` or `P` | `G04 X2.` |
| A subprogram call or a return with `P` | `M98 P1000`, `M99 P60` |
| `R` with a number and no `=` behind it: a radius, or a value of a cycle or a tap | `G02 X20. Y15. R12.5`, `G74 Z-10. R2. F625`, `G81 X10. Z-10. R2.` |
| A chamfer or a corner radius with a comma in front | `G01 X20. ,C1.`, `G01 X20. ,R2.5` |
| A `G` number with decimals | `G54.1 P3`, `G12.1` |
| `G43` or `G44` with `H` | `G43 Z50. H1` |
| `G28`, `G30`, `G52` or `G92` with an axis | `G28 U0 W0` |
| `G50` or `G92` with `S` | `G92 S3000` |
| `G65` or `G66` with `P`, `G10` with `L` or `P` | `G65 P9010 A1.` |

In the Siemens language `R12` is the name of an R parameter: `R12=5` or `X=R12` is no mark. Neither
are `RND=2`, `CR=12.5`, `RP=20` and the other words that begin or end with an `R`. A builder can
rename the word for the corner radius to plain `R` (machine data 10654). gEdit does not know that
setting: it takes `R5` for ISO code there and refuses.

The marks are for the controls this dialect is written for, the 840D sl and the 828D. Older Siemens
controls (810, 840, 840C) have a speed limit `G92 S300` in their own language, which gEdit takes for
a mark too.

A `G` number of this list counts only together with its word and in a block of plain words. The
builder of a Siemens machine can give such a number a meaning of its own, so `G80`, `G49`, `G21` or
`G98` alone say nothing.

**What gEdit does not recognise:** a program that the control reads in ISO mode from the start, with
a `G290` further down and none of these marks above it. The text looks like Siemens code (`G90 G54`,
`G01 X10. F200`, `G290`), so gEdit reads it as Siemens code and the commands run. An arc or a cycle
with `R` and a comment in round brackets are marks, so mostly moves, tool changes and speeds are
left, and most of these mean the same in both languages. Two things do not: a number without a
decimal point (in ISO mode the control can be set to read `X100` as 0.1 mm), and a tap written
without `R` (`G84 Z-10. F625`), whose speed and feed the scale commands would change. If your
control starts in ISO mode, say so in the settings of its machine. With a `G291` in the first block
gEdit knows that part without the setting.

**A control that starts in ISO mode.** Give the program a [machine](machines.md) of the Sinumerik
dialect with **Language at power-on** set to *The control starts in ISO mode*. On the control this is
machine data 20150, the entry for G group 47 (`$MC_GCODE_RESET_VALUES[46]`): 1 is `G290`, 2 is `G291`.
gEdit then takes every program, also the second one of a file and each tagged section, as ISO code
from its first line to its first `G290`. A program that starts with `PROC` stays Siemens code. On such
a machine a second program is also one that starts in ISO style behind the end of the first (`M30`,
`M2`, `M17`, `RET`, `M99`): `O0002`, `:0002`, or a line that begins with `%`. Lines behind a program end
without such a start belong to the program above them, for a Siemens program may jump there. Where
nothing switches back, the messages say *the machine starts in ISO mode and nothing switches this
program to the Siemens language*, and all commands of the list below refuse; read such a program with
a Fanuc dialect. Taken from the manuals, not tried on a machine.

Two things depend on the control, and nobody has tried them on a machine:

- **In which language the next program of a file starts.** Without the setting gEdit takes the Siemens
  language. If your control stays in ISO mode there, do not run commands on that program.
- **A blank inside a number** (`X1 0`) in ISO mode. gEdit reads two words. Take such blanks out
  yourself before you trust a number there.

**What refuses.** The message names the line of the `G291`, or of the `G290` the ISO part stands
above, or says that the machine starts in ISO mode.

- The commands that need positions, the Backplot and Scale spindle speeds refuse when the lines they
  get hold a piece of the ISO part or stand below it in the same program. A tap in the ISO part
  (`G84`) is no tap in the Siemens language, so its speed would change and its feed would no longer
  fit. A selection above a `G291` [runs](scripts.md#the-built-in-commands); Scale spindle speeds then
  leaves the speed that is still in force at the `G291` as written and says so.
- **Renumber** and **Remove block numbers** refuse the whole program, because they do not see that
  `G71 P50 Q60` or `M99 P50` in the ISO part names a block number.
- **Remove comments**, **Convert case** and **Insert spaces** refuse when one of the lines they get
  is in the ISO part. They do not know its comments in round brackets, and `R2.5` is one word there
  but the parameter `R2` in the Siemens language. Select the lines of a Siemens part and run the
  command on them. A selection that lies wholly outside the ISO part is judged by its own lines only,
  so it runs also when the ISO part holds `O0815`, `#1=5` or `G71 P50 Q60`.
- The same three refuse a line with a `;` inside round brackets, such as `(PART ; REV B)`, up to the
  last `G290` or `G291` of the program, also where gEdit found no ISO part: they would cut the comment
  in two. In a program with neither code nothing changes.
- **Edit Cycle** and **templates** refuse with the cursor in the ISO part: a `G81` there is no cycle
  Edit Cycle knows, and a `CYCLE81` would be the wrong language.

**What runs.** **Remove empty lines** and **Block skip** do their work in the ISO part too. *Remove
block skip* leaves a `/` in the middle of an ISO block where it is, because only ISO mode has it
there. On the whole program, or on lines of the ISO part, Block skip can still refuse because of a
line it takes for Fanuc code, such as `#1=5` or `G71 P50 Q60`. Do not change the dialect to Fanuc
then: the Siemens part would be read wrongly instead. Edit these lines by hand.

**Compare** reads the ISO part as ISO code: round brackets hold a comment, also with a `;` inside, so
`(A ; B) Y5.` and `(A ; B) Y7.` differ with *Comments* ignored. With *Block numbers* ignored a block
keeps its number when a `P`, `Q` or `GOTO` of the ISO part names it (`G71 P50 Q60`, `M99 P60`), and
all blocks keep theirs when such a target is a variable (`M99 P#1`). `X50` and `X50.` always differ
there, because gEdit does not know how the ISO mode of your control reads a number without a point.
Siemens code can stand in lines gEdit takes for the ISO part, for example a Siemens subprogram without
`PROC` on a machine that starts in ISO mode. A bracket behind a name or a sign (`CYCLE81(50,0,1,-5)`,
`X=AC(10)`) is therefore no comment, so a change in it shows, and a block that `GOTOF N50` names keeps
its number. A comment behind some ISO words (`END1(LOOP)`, `POPEN(A)`) shows as well.

**What gEdit does not check in the ISO part:**

- **Check Program** warns at a `G291`, or at the first block of an ISO part above the first `G290`,
  and leaves out the comparison with the travel;
- the **tool list** reads no tool, feed or speed there. A row *Not read: lines 40 to 62 in the ISO
  dialect* stands in its place. The part may have changed the tool, so a feed or speed between it and
  the next tool call is in no tool's range, and a line below the table names it;
- the **program map** has one row for the part, *ISO part up to line 62, not read*. F7 passes over
  its tools;
- **hover** says that the line is in the ISO part and is not explained, and **completion** offers
  nothing there. The `G291` and the `G290` themselves are explained;
- the **inspector** reads the ISO part as Siemens code, and the codes, the feed and the speed it shows
  as in force can be wrong there and behind the part;
- **Upper-Case Typing** and **Auto Space** do not know the comments in round brackets while you type;
- **Insert File** puts the text of the file in as it is, and the automatic block number behind Enter
  carries on in the ISO part as in a Fanuc program.

### Machine builders on Sinumerik

gEdit has no machine preset for WFL, Index or DMG MORI. Their cycles and M codes are the
builder's, and hover does not explain them. For their channels there are
[channel presets](channels.md#presets-and-what-to-check-on-your-machine).

**WFL Millturn: `X1` and the tool change.** The builder's tool-change cycles switch `X1` by
themselves. `TLCH1`, and `TLCH4` where it changes a tool of the pick-up magazine into the turning,
boring and milling unit, switch to diameters after a turning tool and to radii after any other;
`TLCH4` with the prism adapter always switches to diameters. gEdit does not know these cycles, so
it does not see the switch. When a program writes `DIAMOF` before it retracts and relies on the
next tool change for the change back, gEdit goes on reading radii: Extents and the Backplot then
show a turned diameter of 60 as 120. No choice of the setting *X is a diameter at power-on* is
right for the whole program. Where you can, write `DIAMON` behind the tool change; otherwise do not
trust an `X` value, and do not translate, scale or mirror such a program in `X`. The tool list does
not find the tools of these cycles either.

### Citizen Cincom

gEdit has no Citizen dialect. The program usually opens as a Fanuc lathe program, and the moves,
the comments and most `G` codes are read right. These are not:

| Written | On the machine | What gEdit makes of it |
|---|---|---|
| `T0300` | selects tool 3 | cancels an offset. The tool list shows the tool only where its offset is called (`T03`), or not at all |
| `T03` | calls offset 3 | tool 3 |
| `S1=2500`, `S2=2000` | the speeds of the main and the back spindle | speeds of 1 and 2. **Scale spindle speeds changes the number of the spindle**: at 50 % `S2=2000` becomes `S1=2000` |
| `M06`, `M07` | close and open the collet of the main spindle | tool change, coolant |
| `M08`, `M09` | check the material | coolant on and off |

So do not trust the tool list or the code help on these codes, and do not scale the speeds.

**The channels.** One program holds the groups `$1` and `$2` (and `$3` on some machines). Each
group ends with `M02` and `%`. A wait is `!`, the number of the other group and `L` with a number:
`!2 L5` in `$1` meets `!1 L5` in `$2`. There is no preset, but you can set this up on a
[machine of your own](channels.md) of the Fanuc lathe, under **Channels**:

| Field | Value |
|---|---|
| How are the channels stored? | *All in one program* |
| The channels | `1` and `2` |
| Advanced: a section starts at the line matching | `^\s*\$(?<channel>[1-9])(?!\d)` |
| Advanced: a section ends at the line matching | `^\s*\$0(?!\d)` |
| Advanced: Section lines take no block number | ticked |
| Advanced: these codes are found by a pattern | `!\s*[1-9]?\s*L\s*(?<mark>\d{1,3})(?!\d)` |
| Paths named by | *Every path* |

The patterns are written from the builder's manual, and no page of it shows a whole program file.
Look at a file of your own first: they only work when `$1` stands at the start of its line. Watch
four things:

- **Three groups need more.** With two groups *Every path* is always the other one. With three,
  the number behind the `!` says which group is meant, and the pattern that reads it,
  `!\s*(?<channels>[1-9])\s*L`, can only be written into the [machines file](machines.md#where-the-file-is-and-how-to-back-it-up),
  not into the form.
- **Only the `!` waits are compared.** The machining patterns `G600` to `G660`, `G999` and `N999`
  make the groups wait for each other too, and *All waits match* says nothing about them.
- **Check Program reports the second group as text behind the program end**, because the first
  group ends with `M02` and `%`. Ignore that finding.
- **Tick *Section lines take no block number*.** Without the tick, Renumber gives the lines `$1`
  and `$2` a number (`N70 $2`), and then no group is found any more. With it, Renumber, the number
  on Enter and templates write none on `$0`, `$1` and `$2`, and the numbering goes on behind them.
  A number that is already there stays, because a jump may name it, and Results says so: take it
  off by hand if nothing jumps to it. The number that Enter writes on a new, empty line stays too
  if you then type `$2` behind it: delete it.

### Traub TX8i

A Traub program looks like a Fanuc lathe program and is none. It also writes `$1`, `$2` and `!`
waits, but the everyday codes mean other things: `G59` adds a shift, `G70` is a roughing cycle,
`G82` taps, `G84` drills deep holes, `G92` limits the speed, and `G94` and `G95` are the feed per
minute and per revolution. `G97 V25 X10` works out a speed from a cutting speed and a diameter,
so its `X10` is no move. `L1=20` sets a variable. You can edit such a program. Do not let gEdit
transform, scale or compute it, and do not trust the code help.

## Writing your own profile

You can write profiles and code files of your own: a profile for the programs of one
machine or one folder (their numbering step, the files they come in, the way you want typing
to behave), and a code file with the M codes your machine builder added. They live in two
folders next to the settings, are managed on `Settings ▸ Profiles`, and are laid over the
profile they start from, so a file is usually a few lines. Everything about them, with an
example profile, an example M-code table and the rules that decide when a profile of yours
is used, is on its own page: [Your own profiles and code files](profiles.md).

What differs from machine to machine in how a control *reads* a program belongs in a
[machine configuration](machines.md) instead, not in a profile
([which is which](profiles.md#profile-or-machine)). A script of your own is the third
way to shape gEdit — see [scripts.md](scripts.md). A script always gets the profile and the
code database of the document it runs on, **with the document's machine already applied**,
so it can be written against whatever dialect and whatever G-code system is in front of it
instead of assuming one. That includes a profile of yours.
