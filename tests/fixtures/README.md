# Test fixtures

Sample NC files for unit tests, performance generators and the runtime harness.

## Provenance

Every file here is synthetic, with one exception below. It was written for gEdit by the
project, from the syntax notes in `docs/planning/syntax/`, and was not copied from a
machine, a CAM system, a control manual or a customer program. None of these programs is
meant to run on a machine.

The one exception is `nc/owner-public/<profileId>/`: programs the owner handed over as
safe to publish (phase 2 plan §9.2, owner decision D45), checked with
`tests/gen/check-anonymized.mjs` first. They keep the bytes the CAM system wrote, carry no
marker, and each has a line in the [`nc/owner-public/`](#ncowner-public-the-owners-own-programs)
section here: the control, a generic description of what it makes, the hand-over date and
the owner's permission. Any other real program stays in the gitignored `tests/real/` and
is never committed.

Each file starts with a comment that says so (`WRITTEN FOR GEDIT ...`). The
exceptions are:
- In Klartext programs, where `BEGIN PGM` must come first, the comment is block 1.
- In Okuma programs with the `$NAME.MIN%` / `$NAME.SUB%` header and Sinumerik programs with
  the `%_N_NAME_MPF` / `%_N_NAME_SPF` transfer header, which must be the first line, the
  comment is the second line.
- In files with a byte order mark or a NUL leader, the comment follows the BOM or the
  leader.
- `empty.txt` has no room for a comment.
- The owner's public programs (above) carry none.

`tests/unit/fixtures.test.ts` checks the marker (in the first two lines), the line endings
of the hand-written files, and that each file's name appears in backticks here.

## Rules

- `.gitattributes` marks `tests/fixtures/**` as `-text`, so git never converts line
  endings. The bytes in the repository are the bytes the tests see.
- Do not edit `nc/encoding/` by hand. Change `tests/gen/gen-encoding.mjs` and run
  `node tests/gen/gen-encoding.mjs`. `node tests/gen/gen-encoding.mjs --check` and the
  unit tests fail when the committed files differ from the generator output.
- Hand-written files use LF, except the three CRLF files named below and
  `scripts/tool_list/fanuc-preselect/input.nc`. Save them with an editor that keeps line
  endings. `tests/unit/fixtures.test.ts` checks endings under `nc/` only; a new CRLF
  fixture there also goes into its `crlf` list.
- New fixtures need a line in this file and, for `nc/`, an expectation in
  `expected/detect/<folder>.json` — one file per folder of `nc/`, read by
  `src/lib/core/profiles/detect.test.ts`, which fails on a file it has no answer for — and
  an outline golden in
  `tests/fixtures/expected/outline/`. `src/lib/core/profiles/outline.test.ts` walks every
  openable `nc/` fixture, so a new one gets a golden of its own: run
  `npx vitest run outline -u`, review the generated file, and commit it — CI fails on a
  fixture whose golden is missing.
- The runtime harness reads several of these folders too: the detection and outline
  goldens (`m3-profiles`, `m3-outline`, `m3-nav`, `m6-lathe-detect`, `m6-lathe-nav`, the
  `m8-*` scenarios), the transform and script cases (`m4-transforms`, `m4-scripts`,
  `m6-lathe-renumber`, `m6-lathe-scripts`, `m8-*`), a modal golden
  (`m8-sinumerik-diamon`) and `exit/` (`m5-exit`). A changed golden can fail a runtime
  scenario as well as a unit test.

## `nc/fanuc/`: Fanuc-style ISO programs

| File | Contents |
|---|---|
| `f01-mill-3tools.nc` | **CRLF.** A 3-tool milling program: `%`, `O1001 (BRACKET)`, a header tool list, `T1 M6` followed by the preselect `T2`, `G43 H`, `M8`, the cycles G81/G83/G84 with `G80`, `M98 P2000`, `M30`, `%`. It is also the source for `gen-large.mjs --dialect fanuc`. |
| `f02-packed.nc` | Words without spaces: `N10G0G90X0Y0`, a duplicate `N10` with `N10T1M6`, `M06T2`, `T3G43H3M6`, the macro words `#101=[#1+2.]` and `IF[…]GOTO100`, the block-skip forms `/1N90`, `/N100` and `N120/G0`, and a bare `N100` as the jump target. |
| `f03-multi-program.nc` | A main program `O3001` and a subprogram `O3002` ending in `M99`, between one pair of `%`. The main program has `T5` and `M6` on separate lines and `T6 G43 H6 M6` (words between T and M6). |
| `f04-feed-modes.nc` | Feed modes G93/G94/G95, `G96`/`G97` with `G50 S`, `G84` tapping in G95 with the pitch as F, and `F#101`. |
| `f05-comments-edge.nc` | `(T1 M6)` as a comment, unclosed `(` comments, comments before, between and after words, `(A)(B)`, a block-skipped comment, and `(NEXT: T1 M6)` trailing a move. |
| `O1234` | A file without an extension, with the packed tool change `N10T1M06`. |
| `f07.tap` | A short program with the `.tap` extension. |
| `f08-tapping.MIN` | A Fanuc mill program with drilling, left-hand and rigid tapping (`G81`, `G74`, `M29` + `G84`), saved with the Okuma `.MIN` extension: the extension weighs 20 (R1), and clear Fanuc mill content outweighs it, so the tap feeds are read as Fanuc leads and not as Okuma feeds. (`G84.2`/`G84.3` are left out: the mill database does not describe them yet.) |
| `detect-fanuc.txt` | A complete program in a `.txt` file, so only the content decides the dialect. |

## `nc/fanuc-lathe/`: Fanuc-style turning programs

Written from `docs/planning/syntax/syntax-fanuc.md` §4-§8. `l01`-`l04` and `l06` are
G-code system A, `l05` and `l07` system B; the expected system per file is in
`expected/detect/fanuc-lathe.json` next to the expected profile.

| File | Contents |
|---|---|
| `l01-turning-a.nc` | **CRLF.** A three-tool turning program in system A: `%`, `O2001 (PIN D30)`, a header tool list, `G21 G40 G99`, `G28 U0 W0`, `T0101`, the speed clamp `G50 S2500` with `G96 S220`, the two-block `G71` with the `N100`-`N200` profile and `G70 P100 Q200`, the retract `G00 X100. Z100. T0100` that is **not** a tool change, `T0303` with the two-block `G76`, a `G92` pass list and one `G32` pass, `T0505 G00 …` with `G83` on a C position and `G80`, `M30`, `%`. |
| `l02-packed.nc` | Words without spaces and every turret spelling: `N10T0101M8`, `T101`, `T1`, `T0111` (a second offset for the same station), the offset cancels `T0100`, and a lower-case block. |
| `l03-multi-program.nc` | A main program `O2003` calling `O2102` twice with `M98 P2102`, and the subprogram with a `G71`/`G70` pair and `M99`, between one pair of `%`. |
| `l04-references.nc` | One of every block reference: `IF […] GOTO 300`, a plain `GOTO 900` whose target is missing, the local call `M98 Q500`, the other-program call `M98 P2005 Q500` (a block of program 2005, never rewritten), `M99 P300`, and a duplicated `N500`. |
| `l05-system-b.nc` | System B: the clamp `G92 S2200`, feed per revolution `G95`, the single cycles `G77` and `G78`, and a `G33` threading pass. |
| `l06-decimal.nc` | The same values with and without a decimal point: `X50`/`X50.`, `Z1000`/`Z1000.`, `F155`/`F155.`, `G83 … Q6000 K3` against `Q6.`, `C90000` against `C90.`, and the dwells `G04 X1.5`, `G04 U2` and `G04 P500`. |
| `l07-system-b-drill.nc` | Six `G99 G83 …` cycle-return blocks against one `G92 S2000` clamp: the program that decides whether variant detection counts a pattern once or per line (phase 2 plan §8.1). |
| `l08-named-programs.nc` | Three programs named instead of numbered (30i family): the main program `<SHAFT_T12-F0.2>` calls `M98 <GROOVE_T3_M30> L2` and `M98 <CHAMFER_F12>`, and both subprograms start with their bracketed name. Every name holds a `T`, `F` or `M30` that must not read as a tool change, a feed or a program end. |
| `l09-y-axis-lathe.nc` | A Y-axis lathe (M9, WP9.6): five-digit `T` words, `G50 S` and `G96`/`G97`, and a live-tool face pocket milled in `G17` whose 22 `X… Y…` moves outnumber the turning markers, with the reference returns such a post writes, `G30 U0. V0.` and `G30 W0.`. It opened as a mill until the lathe's reference-return rule read `G30` and `V`. |
| `O2001` | A turning program in a file without an extension. |
| `detect-lathe.txt` | A complete turning program in a `.txt` file, so only the content decides the dialect. |

## `nc/sinumerik/`: Siemens Sinumerik 840D turning programs

Written from `docs/planning/syntax/syntax-sinumerik.md` §2-§8. Diameter programming is on
at the top of each of them, because that is the profile's documented default (phase 2 plan
§8.5, owner decision D35); `s02` and `s05` switch it. The `.MPF` and `.SPF` extensions are
written in upper case and still count as `mpf` and `spf`.

| File | Contents |
|---|---|
| `s01-shaft.MPF` | A three-tool shaft: the transfer header `%_N_SHAFT_MPF` and `;$PATH=`, a header tool list between separator lines, `G18 G90 G95 G40 G500 DIAMON`, `MSG("…")` in front of each operation, `T="ROUGH" D1` with `G96 S200 LIMS=3000 M4` and the stock-removal call `CYCLE95("…",…)`, which is recognized and not described, `T3 D1` for a `G42` finishing pass with a `G3 … CR=2` corner, `T="THREAD_M40"` cutting three straight `G33 Z… K1.5 SF=0` passes, `MSG()` and `M30`. |
| `s02-drill.MPF` | A flange: a centre hole on the turning axis with `G17` and `CYCLE83(…)`, then driven tools on the face — `SPOS=0`, `DIAMOF`, `TRANSMIT`, `G17 G94`, the tool spindle as `S3=2400 M3=3`, `MCALL CYCLE83(…)` over three positions and the cancelling `MCALL`, `M3=5`, `SETMS(3)` for three `CYCLE84(…)` tapping calls, `SETMS(1)`, `TRAFOOF`, `DIAMON` and `G18 G95`. |
| `s03-sub.SPF` | A subprogram: `%_N_GROOVE_SPF`, `PROC GROOVE(REAL XBOT, REAL ZPOS, INT PECKS)`, `DEF REAL` and `DEF INT`, the `R` parameter `R10`, the labels `NEXT_PECK:` and `LAST_CUT:` with `IF … GOTOF` and `GOTOB`, values written `X=XNOW`, the dwell `G4 F0.3`, `MSG("…")` and `MSG()`, the calls `L20`, `L30 P2`, `CALL "…"`, `EXTCALL "…"` and `PROBE_DIA(1,,3)`, and `M17`. |
| `s04-packed.MPF` | No transfer header, packed words (`N10G18G90G95`, `T1D1`, `G0X90Z2`), the block skips `/` and `/1`, a lower-case block, and every form of the `T` word: `T1`, `T12`, the offset cancel `T0 D0` that is **not** a tool change, `MSG("T1 ROUGH")`, which names a tool inside a string and is not one either, and the spindle forms `T1=5` (tool 5) and `T2="PARTOFF"` next to `M1=4`, `M1=5`, `M2=4` and `M2=5`, which switch spindles and are neither a stop nor the program end. |
| `s05-diameter.MPF` | Diameter programming assumed on at the top, then switched three ways — `DIAMOF`, `DIAM90` with a `G91` step, `DIAMON` — plus the clamp `G26 S3000`, `G710`, the dwells `G4 F1.5` and `G4 S2` (two spindle revolutions, not a speed) and the optional stop `M1`. |
| `s07-mill-turn.MPF` | A hub on a turn-mill centre (M9 NC review F3): one turning operation (`DIAMON`, `G96 S220 LIMS=3000`) and three milling operations on the face, each after `T="…" D1` and `M6`, with `SETMS(4)`, `CYCLE800(…)`, `POCKET4(…)`, `SLOT1(…)` and `CYCLE83(…)`. The milling operations outnumber the turning one, and it opened with the milling profile until the turning words vetoed that profile (`detect.vetoes`). |
| `SHAFT_OP20` | A part-off program in a file without an extension, so only the content decides the dialect. |
| `detect-sinumerik.txt` | A finishing pass and a centre hole in a `.txt` file, so only the content decides the dialect. |

`s06-milling.txt` was written for this folder at M8 and moved to `nc/sinumerik-mill/` at M9,
when the milling profile arrived.

## `nc/sinumerik-mill/`: Siemens Sinumerik 840D milling programs

Written from `docs/planning/syntax/syntax-sinumerik.md` §2-§6 for the milling profile of M9
(WP9.1, roadmap R2): `M6` changes the tool, with the `T` of its block or the last one before
it, so the `T` a post writes right after the change preselects the next tool and is no
change. They open with `sinumerik-mill`, and with its margin over the turning profile
(`expected/detect/sinumerik-mill.json`).

| File | Contents |
|---|---|
| `m01-plate.MPF` | Three tools named as strings: the transfer header, `G17 G90 G94 G40 G710`, `TRAFOOF` and `CYCLE800()` at the top, `T="NAME" D1` then `M6` then the next tool preselected as `T="…"`, `CYCLE832(…)` on and off around each operation, face milling with `CYCLE61(…)`, `MCALL CYCLE83(…)` over four holes, `T0` preselected after the last change and an `M6` at the end that puts the tool away. |
| `m02-five-axis.MPF` | 3+2 and five-axis words: `G75 Z0 FP=1` and `G75 X0 Y0 FP=1` retracts, `T5 M6` in one block, `CYCLE800(…)` with all 16 arguments and `CYCLE800()`, `DYNROUGH`/`DYNFINISH`/`DYNNORM`, `CYCLE832(…,_ORI_ROUGH,…)`, `TRAORI`, `ORIWKS`, `ORIAXES`, moves with `A` and `C`, `TRAFOOF`, and `T0 M6` at the end, no tool change. |
| `s06-milling.txt` | A milling program without the `%_N_` transfer header and without a Siemens extension (the case of the owner's `Demo_1.mpf`): `WORKPIECE(`, a bare `CYCLE800`, tool names as strings, `MSG("…")`, arcs with `CR=`, `MCALL CYCLE81(…)`, `X=AC(…)`, `Y=IC(…)` and `TRAORI`/`TRAFOOF`, most of them on lines that move Y. Detection reads it as Sinumerik on these markers alone (R1), and as milling by its `M6` blocks and `G17`/`G94`. Written at M8 for `nc/sinumerik/`. |
| `detect-sinumerik-mill.txt` | Two drilling tools written `T1 D1`, `M6`, `T2` in a `.txt` file without the transfer header, so only the content decides the dialect, and the profile. |

## `nc/heidenhain/`: Heidenhain Klartext programs

| File | Contents |
|---|---|
| `h01-3tools.h` | **CRLF.** `BEGIN PGM`, `BLK FORM`, `* -` section headings, `;` comment blocks and trailing comments, `TOOL CALL 1 Z S3000`, `CYCL DEF 200 ~` with continuation lines, `CYCL CALL`, `M99` calls, `FMAX`, `RL`, `CALL LBL 1` with `LBL 1`/`LBL 0` after `M30`, `END PGM`. It is also the source for `gen-large.mjs --dialect heidenhain`. |
| `h02-tool-names.h` | `TOOL CALL "MILL_D10" Z S5000 F800 DL+0.1`, a `TOOL DEF` preselect, `DECLARE STRING QS1` with `TOOL CALL QS1`, and the indexed tool `TOOL CALL 12.1`. |
| `h03-speed-only.h` | `TOOL CALL Z S5000` and `TOOL CALL S6000 F900`, which change the speed but not the tool. |
| `h04-cycle-feeds.h` | Cycle 200 with a numeric `Q206` and with `Q206=FAUTO`, cycle 207 with the pitch `Q239`, and the feeds `FAUTO`, `FZ`, `FU`, `FQ50` and `F` with a `Q50 =` assignment. |
| `h05-tool-axis.h` | The same tool number twice: `TOOL CALL 4 S6500` with no axis (a speed change) and `TOOL CALL 4 Z S7000` with one (a sister-tool swap, a real call). |
| `h06-same-tool-speed.h` | The tool in the spindle called again only for a new speed: `TOOL CALL 4 S4000` after `TOOL CALL 4 Z`, the same with a named tool `"DRILL_8"`, and `TOOL CALL 12 S1900` after `TOOL CALL 12.1` (another tool) then `TOOL CALL 12 S2000` (speed only). |
| `detect-heidenhain.txt` | A complete program in a `.txt` file. |

## `nc/heidenhain-iso/`: Heidenhain DIN/ISO programs

Plan step D7.4. Written for gEdit from [the syntax note](../../docs/planning/syntax/syntax-heidenhain-iso.md);
not run on a machine or a programming station. Expected detection is in `expected/detect/heidenhain-iso.json`.

| File | What it holds |
|---|---|
| `i01-plate.i` | A two-tool program in millimetres: tool definitions with `G99`, a contour repeated by a label (`G98 L1`, `L1,2`), `G24` and `G25`, a ring pocket in polar coordinates and the same one with `X` and `Y`, a jump by `D09`, cycle `G200` in the three forms a file may write (one block, a line per value, lines joined by `~`) with `M99` and `G79` calls, a datum shift with `G54`, a call of another program, a subprogram behind `M2`, and the last block with the program name. |
| `i02-inch.i` | An inch program (`G70`): a tool called by its name, blocks packed without blanks, values such as `X+.25`, a contour with `R` arcs, block skip in front of the block number, and the shorter last block `N999999` of the older controls. |
| `i03-older-cycles.i` | The cycles with `P01`, `P02` and so on: `G83`, tapping `G85` and the slot `G74`, called with `M99` and `G79`, the stop `G38`, the dwell `G04 F`, and the last block with the name but without its `%`. |

## `nc/fagor-8065/`: Fagor CNC 8065/8070 milling programs

Plan step D7.7. Written for gEdit from [the syntax note](../../docs/planning/syntax/syntax-fagor.md);
not run on a machine or a simulator. Expected detection is in `expected/detect/fagor-8065.json`.

| File | What it holds |
|---|---|
| `f01-plate.nc` | A plain three-tool program: facing, a drilling cycle `G81` and a tap `G84` at several points. It holds no word that only this control writes, so it opens as another dialect until the profile is set by hand. |
| `f02-jumps.nc` | A subroutine and a program in one file, numbered from `N10` each: `N30:` with the colon of a jump target, `$GOTO` to a number and to a label, `#RPT` with numbers and with labels, `#ABORT`, block skip. |
| `f03-comments.nc` | Comments in brackets, behind `;` and over several lines between `#COMMENT BEGIN` and `#COMMENT END`, and texts with comment signs, brackets and quotes in them. |
| `f04-language.nc` | The `$` words (`$IF`, `$FOR`, `$SWITCH`, `$WHILE`, `$DO`), parameters and variables, functions, texts stored with `#DEF`, `X2=50`, `S1=1500`, `M3.S1`. |
| `f05-frames.nc` | Statements that change how positions are read: `#CS`, `#RTCP`, `G73`, `#SCALE`, `G11`, `#MCS`; `G36`, probing and an arc with `R1=`. |
| `f06-calls.nc` | Three subroutines and a program: calls with `LL`, `L`, `#CALL`, `#PCALL` and `#MCALL` by name and by path, `G180` with values, `#EXEC`, `#EXBLK`, `NR`, points with `G160`. |
| `f07-inch-no-numbers.nc` | An inch program without block numbers, with values such as `X-.5` and a jump to a label. |
| `f08-words.nc` | `T`, `S`, `F`, `M6` and `G91` in a comment over several lines, in a text, in a name, behind `#PCALL`, `G180` and `G160`, where they are no codes. |

## `nc/okuma/`: Okuma OSP turning programs

Since R1 the `.min`/`.sub`/`.ssb` extensions weigh 20, not decisively: they no longer decide
detection on their own, and clear Fanuc content in a program of that extension outweighs
them (`f08-tapping.MIN`, under `nc/fanuc/`). Written from
`docs/planning/syntax/syntax-okuma.md` §2-§8. A unit system changes what a
number is worth, never how the program looks, so the files read the same under each of the
profile's three unit systems; the numbers themselves are chosen for a 1 mm machine, the
profile's assumed default. `o01`-`o03` and `o05` are main programs with the `$NAME.MIN%`
transfer header, `o04` a subprogram file with the `$NAME.SUB%` header. The expected profile
per file is in `expected/detect/okuma.json`. `expected/detect/_improvements.json` holds
detection cases written out as inline text: `o01-flange.MIN` under `.nc`, `.txt` and no
extension, and three short synthetic programs written during the NC review (no header but a
`G71` thread cycle with `H` and `D`; a `G77` tap with `K`; a `$` continuation line).

| File | Contents |
|---|---|
| `o01-flange.MIN` | A four-tool turning program: `$O01-FLANGE.MIN%`, `O1001`, `N1 (…)` operation comments, the clamp `G50 S2500` before `G96 S180 M03 M42`, the six-digit `T010101` and `T030303` next to the four-digit `T0202` and `T0707` on purpose, a `G42`/`G40` finishing pass, and two `G74` cycles - a centre hole and a face groove - whose `T0203` and `T0708` change only the offset of the end point and are **not** tool changes, `M02`, `%`. Its header decides the dialect under any extension, and its six-digit `T` words carry it even without the header. |
| `o02-thread.MIN` | Threading under `G97`: the multi-pass cycle `G71 … B60 D0.7 U0.1 H2.45 L2 F2 M23 M32 M73` (a thread cycle on this control, not a roughing cycle), a `G33 … F2` pass followed by passes that change only `X`, and the dwell `G04 F1`. |
| `o03-live-tool.MIN` | Driven tools on the face: `M110` alone in its block, `M146`, `G94`, `SB=2000 M13`, a modal `G181` drilling cycle repeated at five more `C` positions, `G180`, a `G184` tapping cycle with `Q6`, `M12`, `M147`, `M109`. |
| `o04-sub.SUB` | Two subprograms in one file: `O1234` with the sequence name `NLOOP`, `V1` counters, `X=DIA1+2` expressions, `IF [V1 LT 3] GOTO NLOOP` and `CALL O2345 Q2 DIA1=40 ZL1=-20`; `O2345` with the LAP call `G85 NLAP1 …`, its shape `NLAP1 G81` … `G80`, the short jump `IF […] N100`, `GOTO NEND` and `NEND RTS`. |
| `o05-lap-tap.MIN` | LAP roughing and finishing (`N0100 G85 NAT01 …`, `N0200 G87 NAT01`) along the shape `NAT01 G81` … `G80`, which stands before the calls; the change of cutting conditions on two lines that start with `$` (`$ G84 XA=60 DA=2 FA=0.25`, `$ XB=40 DB=1 FB=0.2`); a `G71` thread cycle whose `H`, `L` and `F` go on over a `$` line; and a `G77` tap with its approach `K`. The lines the `$`-continuation and `G77 … K` tapping detection rules need. |
| `o06-nend-comment.MIN` | A `NEND (UNLOAD) M02` line: the program end and its comment on one line, which used to show as `NEND` plus a run of blanks in the program map. |
| `SHAFT-OP2` | A turning and cross-drilling program in a file **without an extension and without the `$…%` header**, which is how a program copied off the control can arrive: only the content decides the dialect. |
| `O06-THREAD` | A turning program without an extension and without the header whose only Okuma syntax is its `G71` thread cycle, written as the manual writes it: the end point, infeed angle and cuts on the `G71` line, the thread height and lead on a continuation line `$H2.45 … F2` with no blank after the `$`. Before R1 nothing in it was an Okuma marker and it read as Fanuc lathe, where the lead is a feed. |
| `detect-okuma.txt` | A complete program in a `.txt` file, with the header and the modal call `MODIN O3000` … `MODOUT`, so only the content decides the dialect. |
| `o07-no-header.MIN` | (M12.5) A lathe program **without the `$…%` header** whose blocks are mostly modal `N… X… Z…` lines, the way some posts write Okuma code: a numbered line scores on both lathes, so only the markers near the top decide — `G140` (turning mode), a lone `G13` (turret select), `T010101`, `SB=`, `NOEX VTLL[1]=50 VTLD[1]=8` and `G20 HP=1`. The lines the M12.5 detection rules for those markers need. |

## `nc/okuma-osp-mill/`: Okuma OSP machining-centre programs

Written from `docs/planning/syntax/syntax-okuma-mc.md` (D7.1). The machining centre shares the
extensions, the `$NAME.MIN%` header and most words with the lathe of the same make, so detection
decides between the two by the words only a machining centre writes; the expected profile per
file is in `expected/detect/okuma-osp-mill.json`.

| File | Contents |
|---|---|
| `k01-bracket.MIN` | A five-tool milling program with every word that decides for the machining centre: `G15 H1`, `G56 H1` (tool length offset), `G16 H0 Z1000.` (machine coordinates), the cycles `G81`, `G83`, `G84` and `G85` with `R` and the return level `M54` or `M53`, `G71 Z50.` alone in its block and a bolt circle `BHC`. Also `T1 M6` with the next tool prepared in a block of its own, `T0`, arcs with `R` and with `I`/`J`, a `VC1` loop to the sequence name `NLOOP`, `NCYL`, the numbered block skip `/2`, a continuation line `&`, and a subprogram `O2100` with local variables and `NEND RTS`. |
| `k02-no-marker.MIN` | A milling program with none of those words and no header: `G15 H1` (which a lathe can have as an option), `T1 M6`, `G81` with `R` and no `M52`-`M54`. Both Okuma profiles score it the same and it opens with the lathe, on purpose: gEdit does not guess. |
| `detect-okuma-osp-mill.txt` | A complete program in a `.txt` file without the header: the area cycle `FMILR` and the modal call `MODIN O3000` … `MODOUT`, so only the content decides the dialect. |

## `nc/haas/`: Haas milling programs

Plan step D7.2. Written for gEdit from [the syntax note](../../docs/planning/syntax/syntax-haas.md);
not run on a machine. Expected detection is in `expected/detect/haas.json`.

| File | What it holds |
|---|---|
| `h01-gear-cover.nc` | A four-tool milling program with words only this control writes: `G154 P3` work offsets, the circular pocket `G13`, `G187`, the hole circle `G70` and hole row `G72` under a stored drilling cycle (`L0`), the local call `M97 P900`, `M16` as a tool change and the engraving call `G47` with its text in parentheses. |
| `h02-no-marker.nc` | A contour program with no word only Haas writes, so it opens as Fanuc. |

## `nc/mazak/`: Mazak EIA/ISO milling programs

Plan step D7.2. Written for gEdit from [the syntax note](../../docs/planning/syntax/syntax-mazak.md);
not run on a machine. Expected detection is in `expected/detect/mazak.json`.

| File | What it holds |
|---|---|
| `m01-bearing-block.eia` | A three-tool milling program with words only this control writes: `G34.1` (holes on a circle), `G71.1` (chamfering cycle) and `G92.5` (turned coordinate system). Also the tool load with the next tool (`T1 T2 M6`), `G61.1`, the hole grid `G37.1`, the call inside the program `M98 H900` and `T3 T0 M6`. |
| `m02-no-marker.eia` | A drilling program with no word only Mazak writes, so it opens as Fanuc. |

## `nc/mazak-t/`: Mazak EIA/ISO turning programs, G-code series T

Plan step D7.7. Written for gEdit from [the decision paper](../../docs/planning/syntax/mazak-integrex.md);
not run on a machine. Expected detection is in `expected/detect/mazak-t.json`.

| File | What it holds |
|---|---|
| `t01-turned-shaft.nc` | A five-tool turning program with the tool change of the upper turret (`T001T002M6 D001`): `G71` with its contour and `G70`, grooving `G75`, the threads `G76`, `G92` and `G32`, the peck cycle `G74`, a centre tap `G84` and a dwell under `G99`. |
| `t02-two-turrets.nc` | One file for two turrets: `G109 L1` and `G109 L2`, each part with its own `M30`, the waiting codes `M950` and `M951` and an ordering `P10`. The tool of the lower turret is a turret word (`T0101`). |
| `t03-milled-flange.nc` | Driven tools on the face and on the side: `G83`, the synchronous taps `G84.2` and `G88.2`, `X` as a radius between `G122.1` and `G123.1`, and polar coordinate interpolation `G12.1`. |
| `t04-no-marker.nc` | A turning program with no word only this control writes, so it opens as Fanuc lathe. |

## `nc/brother/`: Brother milling programs

Plan step D7.3. Written for gEdit from [the syntax note](../../docs/planning/syntax/syntax-brother.md);
not run on a machine. Expected detection is in `expected/detect/brother.json`.

| File | What it holds |
|---|---|
| `b01-hinge-plate.nc` | A four-tool milling program with words only this control writes: the tool change `G100` (with `L` for the next tool and with the tool given in the block before), the synchronized tapping `G77` without a feed, and the local subprogram `M98 H5000` behind `M30`. |
| `b02-no-marker.nc` | A contour and drilling program that changes tools with `M06` and has no word only Brother writes, so it opens as Fanuc. |

## `nc/ambiguous/`: content that barely decides, or does not decide at all

| File | Contents |
|---|---|
| `fanuc-fragment.txt` | Fanuc blocks without `%` or an O number: only weak markers. Since M12.5 an Okuma program scores its numbered lines too, so the fragment fits Fanuc and Okuma almost equally: it is read as Fanuc mill and flagged "dialect uncertain". |
| `heidenhain-fragment.txt` | Numbered Klartext `L`, `CC` and `C` blocks without `BEGIN PGM`. |
| `comment-only.txt` | Only `( )` comment lines. |
| `mill-4digit-t.nc` | A milling program whose tool numbers have four digits (`T1001 M6`). Until M12.5 they matched the lathe's turret-word rule and the program stayed a mill on the mill markers (`M6`, `G43 … H`, `G17`, `Y` words); since M12.5 the turret-word rule skips a block that writes `M6` or two `T` words. |
| `empty.txt` | Zero bytes. |

## `nc/uncertain/`: dialects gEdit has no profile for (M12.5)

Short programs in the shapes of ISO dialects gEdit has no profile for, written for gEdit
from the shape alone. Detection still picks the closest profile, and `detectResult` calls
each of them uncertain (no certain marker, a family margin below
`UNCERTAIN_FAMILY_MARGIN`), so the status bar shows the dialect with a question mark.

| File | Contents |
|---|---|
| `u01-pm-header.pm` | A milling program with a `%PM` first line, `N9000` and a work offset written `G54 I1`. |
| `u02-bracket-params.nc` | Comments in square brackets and `P<n>=` parameters used as `ZP2`, `FP3`, `XP1`. |
| `u03-dollar-comments.iso` | A turning program that starts with `%1` and writes its comments as lines that start with `$` (`$FACING AND TURNING`). |
| `u04-implied-decimal.ptp` | Signed integers with an implied decimal point (`X+040000`, `F+0200`) and four-digit block numbers. |

## `nc/owner-public/`: the owner's own programs

Programs not written for gEdit: the owner published these programs at
github.com/CNC-Master-xyz/NC-Code and handed them over for this folder on 2026-09-25. Every file
below is **published by the owner at github.com/CNC-Master-xyz/NC-Code, cleared for public use on
2026-09-25**, and is committed byte for byte as it is published there (LF endings, ASCII).
The folder names the profile each program has to open with. Most of them come in the
same few parts posted for several controls, which is what makes them useful: the same
operations in five dialects. `tests/gen/check-anonymized.mjs` flagged cycle numbers, label
numbers and the `%_N_1_MPF` header, nothing personal.

Their goldens carry `"ownerReviewed": false` until the owner has read them (plan §9.2):
`expected/detect/owner-public.json` and `expected/outline/owner-public/`. Where gEdit gets a
program wrong today, the golden holds the **right** answer and the test runs it as an
expected failure (`knownGaps` in the detection table, `_known-gaps.json` for the program
map), so a wrong result is never recorded as the right one and a fix shows up as a test to
update. The known gaps are listed after the tables. The largest program is
`5X_MILLING_VECTOR.H` (9 MB, 99,156 lines); the owner's 376,000-line versions of the 3D
and 5-axis part were left out on 2026-09-27 (41.5 MB for nothing the smaller files do not
show). Speed tests use `gen-large.mjs`, not these files.

**`fanuc-gcode/`** — Fanuc mill.

| File | Contents |
|---|---|
| `2.5D_MILLING.NC` | A 2.5D part with four tools: face milling, pocketing, a contour and chamfering; `T1 M6` with the next tool preselected in the block after it, `G43 … H`, `G69` and `G54` in the header, `M2`. |
| `5-Axis.NC` | A short simultaneous 5-axis program on B and C with one tool, `T2 M6` and `M6 T0` at the end, no comments. |
| `5X_MILLING.NC` | 5-axis milling at constant Z with one ball mill and tool centre point control (`G43.4`), 44,629 lines. |

**`fanuc-lathe/`** — Fanuc-style lathes, G-code system A.

| File | Contents |
|---|---|
| `TURN_1.NC` | A turning part with eight tools, without `%`: OD roughing and finishing under `G50 S`, `G96`/`G97` and `G99`, a two-block `G76` thread, and driven tools under `G98` on the C axis: face and side drilling (`G83`, `G87`), polar-coordinate milling (`G12.1`) and side tapping (`G88`, the feed written as speed × pitch). |
| `TURN.NC` | The same part for a lathe whose control writes Fanuc-style ISO code with codes of its builder, every block ended with `;`: 3-digit `T` words, `G76` in one block, and the builder's own cycles for polar milling, radial drilling and radial tapping. |

**`heidenhain-klartext/`** — Heidenhain TNC Klartext.

| File | Contents |
|---|---|
| `2.5D_MILLING.H` | The 2.5D part: `CYCL DEF 7` and `247`, `PLANE SPATIAL`/`PLANE RESET`, `BLK FORM`, `* -` section headings, `TOOL CALL` with a `TOOL DEF` preselect, a speed-only `TOOL CALL S…`; numbers with a **decimal comma** (`X241,781`). |
| `5-Axis-1.H` | An older-style program: `CYCL DEF 19` tilting, datum shifts with `IX+Q1`, `F MAX` and `R F` written apart, numbers ending in a comma (`X+25,`), `STOP M30`. |
| `5X_MILLING.H` | 5-axis at constant Z with `M128 F…`, decimal comma. |
| `5X_MILLING_VECTOR.H` | Sweep finishing with `LN` blocks and normal and tool vectors (`NX…TZ`), decimal comma, 99,156 lines. |
| `DRILLING.H` | Drilling, tapping, reaming and boring with five tools: cycles 200–203, 206 and 209 as `~` continuation blocks with `;` parameter comments, `CYCL CALL`, `M99` repeats; decimal comma in the Q values (`Q239=1,5`, a pitch). |
| `Demo_1.H` | A 3+2 program with decimal points: `;` comment blocks, `CALL LBL` to datum and swivel labels after `M30`, `PLANE SPATIAL … TURN MB MAX FMAX SEQ-`, `F AUTO`, a speed-only `TOOL CALL`. |

**`okuma-osp/`** — Okuma OSP, the turning program.

| File | Contents |
|---|---|
| `TURN.min` | The turning part for the OSP lathe: `G140`, six-digit `T010101`, `G50 S`, `G96`/`G97`, `G95`, the one-block thread cycle `G71 … F2`, and driven tools with `SB=`, `M13`, `G101` and the tapping cycle `G184`. |

**`okuma-osp-mill/`** — Okuma OSP, the three milling programs for a machining-centre control.
They were in `okuma-osp/` until D7.1 and were moved byte for byte (`git mv`) when the
machining-centre profile arrived; they open with it.

| File | Contents |
|---|---|
| `2.5D_MILLING.min` | The 2.5D part for the machining-centre control: `G15 H1` work offsets, `G56 H1` length offsets, `T1 M6`, no header and no program number. |
| `5X_MILLING.min` | 5-axis at constant Z between `G169` and `G170`. |
| `DRILLING.min` | Drilling, tapping (`G84`), reaming and boring cycles over modal hole positions, and a tapping pass with chip breaking written out as single `G1` moves between `M3`/`M4`/`M5` reversals, 5,044 lines. |

**`sinumerik/`** — Siemens Sinumerik 840D, the turning program. It is a mill-turn program
(driven tools under `TRANSMIT`, many lines that move `Y`) and opens with the turning profile,
as R2 asks of a mill-turn program.

| File | Contents |
|---|---|
| `TURN_1.mpf` | The turning part: `SETMS(1)`/`SETMS(2)`, `LIMS=`, `DIAMON`, `G95`/`G96`, `L131`, `CYCLE97` threading, and driven tools with `S2=`, `CYCLE81` and `CYCLE84`. |

**`sinumerik-mill/`** — Siemens Sinumerik 840D, the four milling programs. They were in
`sinumerik/` until M9 and were moved byte for byte (`git mv`) when the milling profile
arrived (WP9.1); they open with it.

| File | Contents |
|---|---|
| `2.5D_Milling.mpf` | The 2.5D part: `%_N_1_MPF` and `;$PATH=`, `CYCLE800` without arguments, `T1 D1` then `M6` with the next tool preselected, `CR=` arcs. |
| `5X_Milling.mpf` | 5-axis at constant Z under `TRAORI`. |
| `DRILLING.mpf` | Drilling, tapping, reaming and boring with `MCALL CYCLE81`–`CYCLE86 (…)`, a blank before the bracket, the feed in a block of its own before each call, `G75` fixed-point retracts. |
| `Demo_1.mpf` | A 3+2 program without the transfer header: a `;` comment header, `WORKPIECE(…)`, `T="…" D1` and `M6`, `CYCLE800(…)` swivels, `MSG("…")`. |

**Known gaps** (what these programs show gEdit getting wrong; the tests hold the right
answer):

- **Detection.** None since R1: `5X_MILLING_VECTOR.H` opens as Klartext (its `BEGIN PGM`
  decides, and every numbered block, `LN` included, counts for it); the four Siemens milling
  programs open as Sinumerik by their header or their Siemens-only words, and since M9
  (WP9.1) with the milling profile, by their `M6` blocks, `G17`/`G94` and `CYCLE800`;
  `TURN_1.mpf` keeps the turning profile.
- **Program map.** None. The Siemens milling programs are right since M9: one segment per
  `M6`, and the preselected next tool is no change of its own (`DRILLING.mpf` gave nine
  segments for five tools under the turning rule). The three Okuma milling programs are
  right since D7.1 the same way; before it they opened as a lathe and showed no tool change.
- **Tokens.** The `;` that ends every block of `TURN.NC` is `unknown`; `CYCLE800` without
  arguments is `unknown` on Sinumerik; the free cycle name after `CYCL DEF 247` (`INIT.`,
  `REF.PKT`) is `unknown`. (A Klartext decimal comma is read correctly now, `dec/klartext`.)
- **Code help.** No entry for `G69`, `G43.4` and `G64` (mill), `G12.1`/`G13.1` (lathe);
  the builder codes of `TURN.NC`; and the Okuma lathe's `G101`–`G103` and
  `G136`–`G138`. (The machining-centre codes of the Okuma milling programs, `G15`, `G16`,
  `G56`, `G169` and `G170` among them, have entries since D7.1.) `load.test.ts` leaves this
  folder out of its every-code check for that reason.
- **Scripts.** Scale feed reports (does not scale) the `F` of `TURN.NC`'s radial tapping
  cycle, a code the database does not know (`dec/scaling`, TODO Next up 8), and still
  scales the `F` of `M128` as a path feed (open, R10). Scale speed now scales `TURN_1.mpf`'s
  `SETMS(1)` speeds correctly (the Sinumerik main-spindle decision, `dec/scaling`); its
  `okuma-osp-mill/DRILLING.min` tap (`G84`) now leaves its speed too, like its feed
  (`CodeEntry.tappingElsewhere`, the NC review's fix).

## `nc/encoding/`: byte-level cases, generated by `tests/gen/gen-encoding.mjs`

All of them except `nul-heavy.bin` hold the same short milling program.

| File | Bytes |
|---|---|
| `utf8-lf.nc` | UTF-8 without BOM, LF. Contains `Ø`, `°`, `µ`, `Ü` and `→` (not in Windows-1252). |
| `utf8-bom-crlf.nc` | UTF-8 with BOM (`EF BB BF`), CRLF. |
| `cp1252-crlf.nc` | Windows-1252, CRLF, with `Ø ° µ Ü – €`. The file is not valid UTF-8. |
| `cr-only.nc` | ASCII, CR line breaks only (no `0x0A`). |
| `mixed-eol.nc` | ASCII: 10 CRLF, 2 LF and 1 CR; CRLF is the majority. |
| `nul-leader-trailer.nc` | 40 NUL bytes, the program (CRLF), 40 NUL bytes: punched-tape leader and trailer. |
| `nul-inside.nc` | 3 NUL bytes inside two lines, well under 10 % of the file. |
| `nul-heavy.bin` | A comment line, then 512 bytes of which half are NUL: binary data. |
| `utf16le-bom.nc` | UTF-16 LE with BOM (`FF FE`), CRLF. |
| `utf16be-bom.nc` | UTF-16 BE with BOM (`FE FF`), CRLF. |

## `exit/`: the Phase 1 exit-criteria programs

Three programs and the bytes `m5-exit-criteria` and `m5-exit-criteria-nopython` must save
(`expected/`; the built-in commands give the same bytes without Python); they are also the
programs of the screenshots in the top-level README. Written by `exit/gen-exit.py`; do not edit them by hand.
`exit/README.md` describes each file. `tests/unit/fixtures.test.ts` does not walk `exit/`.

## `exit2/`: the Phase 2 exit-criteria programs

The programs, user files and goldens of `m13-exit-criteria` and
`m13-exit-criteria-nopython` (phase 2 plan §2.2, §6 M13 H13). H13a wrote them in M13.

- **The inputs** are written by `exit2/gen-exit2.py`; do not edit them by hand. The two
  report scripts under `exit2/scripts/` are plain files.
- **The goldens** under `exit2/expected/` are what gEdit's own
  TypeScript core and the Python commands (which were bundled then and are built in, in Rust,
  now) made of the inputs, each checked by hand
  against its criterion. The crate test `tests/exit2.rs` holds the ones a command makes.
- **`exit2/README.md`** describes every file, the order of the run and the conventions.
- **Test coverage.** `tests/unit/fixtures.test.ts` does not walk `exit2/`, and no unit test
  reads it. The runtime scenarios are its tests.

Every program is synthetic, written for gEdit in our own words from `docs/planning/syntax/`,
and carries the marker in its first line, or its second under an Okuma or Sinumerik header.
The files of each criterion:

| Criterion | Files | Provenance |
|---|---|---|
| X1 | `fanuc-lathe-a.nc` (CRLF, G-code system A) and `fanuc-lathe-b.nc` (system B) | Written for gEdit from `syntax-fanuc.md` §4–§8. |
| X2 | `okuma-lathe.MIN` with its byte copy `okuma-lathe.txt`, and `sinumerik-lathe.MPF` with its byte copy `sinumerik-lathe.txt` | Written for gEdit from `syntax-okuma.md` and `syntax-sinumerik.md`. |
| X2 | `exit2/scripts/report_modal.py` | A user script written for gEdit. |
| X5 | `repost-old.nc` and `repost-new.nc` | Byte copies of `compare/x5-repost/original.nc` and `reposted.nc`, gEdit's own fixtures. |
| X6 | `search-a.nc`, `search-b.nc` and `search-c.nc` | Fanuc mill programs written for gEdit. |
| X8 | `checks-mill.nc`, `checks-lathe.nc`, `checks-okuma.MIN` and `checks-sinumerik.MPF` | Deliberately wrong programs written for gEdit: one defect of every kind the program checks report on each dialect, each announced by a comment. |
| X9 | `shop/part-17.nc`; the user files `user/profiles/exit2-lathe.json`, `user/profiles/exit2-broken.json` and `user/codes/exit2-lathe.json` | Written for gEdit. The builder code `M13` and its text are gEdit's own example. |
| X11 | `decimal-lathe.nc` and `exit2/scripts/report_machine_params.py` | Written for gEdit. |
| X12 | `twin-single.nc`, `twin_CH1.nc` and `twin_CH2.nc` | Written for gEdit. The wait codes `M1xx` and their defects are gEdit's own examples, as in `channels/`. |

## `compare/`: compare fixtures (WP11.2)

Synthetic programs for the review-mode normalization and the unified diff (X5), read by
`src/lib/core/compare/compare.test.ts`; `compare/README.md` describes each file.

## `channels/`: the M12 channel programs and their goldens

The multi-channel programs (Fanuc multi-path, Okuma two turrets, Sinumerik two channels) with what `resolveDocument` and the wait-code check answer for them; see [`channels/README.md`](channels/README.md). They are not under `nc/`: wait codes such as `M130`, `M9xx` and `M100` are builder codes that no built-in code database describes, and `src/lib/core/codes/load.test.ts` would fail on them there (plan §7.16 #166). `src/lib/core/channels/goldens.test.ts` checks them in place of the detection and outline goldens.

## `p4e/`: the P4e side-by-side programs

`p4e/channels/twin-sections.nc` (two channels in one file) and `p4e/channels/threepath.NC1` to `.NC3` (one file per path) with the owner's wait codes `M901P12` and `M910P123`, read by the runtime scenario `p4-channels`; see [`p4e/README.md`](p4e/README.md). Like `channels/` they are not under `nc/` (builder wait codes), and no unit test walks them.

## `i18n/`: test message sets (P4.37)

Made-up message sets for `src/lib/i18n/locale.test.ts` and `src/lib/app/language.test.ts`: `de` and `de-CH`
(partial German sets that follow English), `pl` (every kind of mistake the set checks report, and the
Polish plural forms), `broken` (a file that holds no messages). They are **never shipped**: nothing
imports them but those tests, which hand them to `loadLocale` as loaders. A language ships only with a
folder `src/lib/i18n/<tag>/` and a row in `LOCALES` (plan §6.9 rule 38); none does in v1.2.0.

## Expectations and golden files

Not NC programs: tables that say what a module must answer. The sample lines in them are
synthetic too, written for gEdit from `docs/planning/syntax/`. `tests/unit/fixtures.test.ts`
walks `nc/` only, so these files are checked by the tests that read them.

| File | Read by | Contents |
|---|---|---|
| `expected/detect/<folder>.json` | `src/lib/core/profiles/detect.test.ts` (also `src/lib/data/profiles/fanucLathe.test.ts`) | The expected profile for every file under `nc/` (`fallback` and `refused` are answers too); `fanuc-lathe.json` adds the expected G-code system. The keys together must equal the `nc/` listing, so a new fixture without an entry fails. |
| `expected/detect/_improvements.json` | `src/lib/core/profiles/detect.test.ts` and `src/lib/data/profiles/okuma.test.ts` | Hand-written detection cases as inline text, each with the answer the first detection (M0) gave and the one it gives now; the leading `_` keeps the file out of the per-folder glob. |
| `expected/detect/programs/l08-g183-macro.nc` | `src/lib/data/profiles/fanucLathe.test.ts`, `okuma.test.ts`, `src/lib/core/profiles/contradiction.test.ts` | A Fanuc lathe program (written for gEdit) that calls a builder's macro as `G183` next to a two-block `G71`/`G70 P Q`: the M8 re-review's case, which opened as Okuma while `G180`–`G189` weighed 100. It lives here and not under `nc/` because no code database can describe a builder's macro code, and every `nc/` fixture has to be described (`load.test.ts`). |
| `expected/detect/programs/tie-numbered-blocks` | `src/lib/data/profiles/detectionLeftovers.test.ts` | Ten numbered blocks with `G96`/`G97` and nothing else (written for gEdit, no extension): the Fanuc lathe and the Sinumerik turning profile score it exactly the same, which is the tie two of the owner's local programs showed (M9, WP9.6). It lives here and not under `nc/` because a tie has no margin, and every `nc/` fixture must win by 3. |
| `expected/detect/owner-public.json` (`knownGaps`) and `expected/outline/owner-public/_known-gaps.json` | `detect.test.ts`, `fanucLathe.test.ts` and `outline.test.ts` | The owner's programs gEdit gets wrong today, each with the reason and the **right** answer (the profile; for the map, every tool change as `[line, tool]`). They run as expected failures (`it.fails`) and get no golden, so a fix fails its test and the entry is replaced by a golden. |
| `tokens/fanuc-gcode.json` | `src/lib/core/nc/tokenizer.test.ts` and the crate's `tests/goldens.rs` | 90 golden lines, 268 tokens. Each entry is `{ line, tokens }` plus an optional `prev` (the incoming `LineState`, default not-a-continuation) and an optional `state` (the expected outgoing one). An entry is compared on the fields it lists; whitespace tokens are left out. |
| `tokens/fanuc-lathe.json` | the same | 81 golden lines, 224 tokens, same format, written for turning: every `T` spelling, `U`/`W` words, the two-block cycles, `G4U2`, `C90000` and `E1.5`. |
| `tokens/heidenhain-klartext.json` | the same | 120 golden lines, 589 tokens, same format. |
| `iso-switch.json` | `src/lib/core/profiles/isoSwitch.test.ts` and the crate's `tests/sinumerik_iso.rs` | Where a Sinumerik program switches to the ISO dialect with `G291`, and lines that only look like it (D7.6). Invented lines. |
| `tokens/heidenhain-iso.json` | the same | 75 golden lines, written for gEdit (D7.4): program names behind `%`, the star that ends a block, `*` in a formula and in a heading, labels and their calls, `D` functions with `P01`, tool calls by number, name and parameter, long addresses (`DL`, `PDX`, `CCPA`), incremental words, cycle definitions in the three file forms, decimal commas and strings. |
| `tokens/fagor-8065.json` | the same | 128 golden lines, written for gEdit (D7.7): `#` and `$` words, `N90:`, `[NAME]`, `#RPT [ ]`, comments over several lines (`prev.comment` and `state.comment`), names and paths behind `L`, `LL` and `#CALL`, `M3.S1`, variables, texts with `\\"` in them. |
| `tokens/okuma-osp.json` | the same | 129 golden lines, 322 tokens, same format: comments, block skips, sequence numbers and names (`NLAP1`), four- and six-digit `T` words, the cycles and macro keywords, `SB=`, the `$…%` header, `X=V1+V2`, and a no-break space before `=`. |
| `tokens/okuma-osp-mill.json` | the same | 82 golden lines, 291 tokens, same format, written for gEdit (D7.1): tool numbers of one to four digits with `M6`, `G56 H1`, `G16 H0`, the drilling cycles with `R` and `M54`, `VC1` variables, the system variables, the numbered block skip `/2`, the `$` and `&` continuation lines, hole patterns and the local variables of a call. |
| `tokens/haas.json` | the same | 72 golden lines, 265 tokens, same format, written for gEdit (D7.2): the work offsets `G154 P`, the pockets `G12`, `G13` and `G150`, engraving with `G47`, the hole patterns, `M97`, `M96`, `M95` and `M109` with their parentheses, variables, `IF … GOTO`, `WHILE`, `DPRNT` and the block skip. |
| `tokens/mazak.json` | the same | 77 golden lines, 259 tokens, same format, written for gEdit (D7.2): two `T` words with `M6`, the decimal G codes, the corner words `,C` and `,R`, the hole patterns, `G92.5`, the mode M codes, `M98` with `H` or a program name, `M998` and `M999`. |
| `tokens/brother.json` | the same | 94 golden lines, written for gEdit (D7.3): the tool change `G100` with `L`, `M06`, the turning offsets `G141` and `G143`, the drilling, tapping and boring cycles with `W`, `V`, `E` and `J`, the hole patterns, the measuring cycles, mirror, scaling and rotation, `M98` with `H`, variables, jumps and the block skip. |
| `tokens/sinumerik.json` | the same | 145 golden lines, 302 tokens, same format, written for turning: `;` comments, the skip levels, packed words, `T`/`D` pairs, the bare command keywords, strings, calls (also `CYCLE840 (…)` with a blank before the bracket), labels, `R1=R2*2`, `$AA_IM[X]`, and a no-break space before `=`. |
| `tokens/sinumerik-mill.json` | the same | 73 golden lines, 237 tokens, same format, written for gEdit by the M9 prelude (P9): milling lines under the syntax `sinumerik-mill` inherits — `T="…"` preselects and `M6`, `CYCLE800(…)`, `TRAORI`/`TRAFOOF`, `ORIWKS`, `MCALL CYCLE81(…)`, frames (`ATRANS`, `AROT`), `G75 FP=1`, labels and jumps — read the way the tokenizers read them at P9. |
| `tokens/sinumerik-call-rules.json` | `src/lib/core/nc/tokenizer.test.ts` (through `OutlineIndex`) | 30 lines `{ line, call }`, 12 calls and 18 not, under `sinumerik` and `sinumerik-mill`: pins the call-rule exclusions of the Sinumerik profile (`CUT3DCC`, `ORIVIRT1`, `ORIRESET(…)`, `WAITS(…)` are no call; `L10`, `CYCLE81(…)`, `POCKET3(…)` are). Written at WP9.3, the data is P9's. |
| `pins/m9-syntax.json` | `tests/unit/syntaxPins.test.ts` | The M9 syntax pins (plan §7.1 "The M9 syntax pins"): every built-in profile's resolved `syntax` and its outline call rules at the P9 commit, and the `deferred` values WP9.3 writes with the golden changes they cause. Only the M9 integration edits it. |
| `expected/owner-public/known-gaps.json` | `tests/unit/ownerPublic.test.ts` and the crate's `tests/owner_public.rs` (WP9.6) | Exit criterion X13 on the owner's published programs: every remaining unknown token outside comments (text, count, first line) and every program-map difference, each with its reason and the work package expected to remove it (`allow` for text that is not code). A file it does not list is clean. Both tokenizers must find exactly its entries. Measured at the P9 commit, re-measured by WP9.6 after Wave A (paths of the Siemens milling programs, the Wave A fixes relabelled); `ownerReviewed` stays false until the owner has read it. |
| `recorded/{commands,random,inner,shared}/*.json` | `src-tauri/crates/gedit-nc/tests/recorded.rs` and `tests/recorded_inner.rs` | The runs the crate is held to, byte for byte: what the retired Python oracle answered in its own behaviour tests (every command run, every call a test makes to an inner part; AD-60), and 50 generated runs per command (`random/`, written by `tests/gen/random_cases.py`). Never edited by hand: a wanted change of output rewrites the cases that differ with `UPDATE_RECORDED=1 cargo test --test recorded` (or `recorded_inner`), and `random/` is written again by the generator. The layout is in `recorded/README.md`. |
| `defined-cycle/cases.json` | `src/lib/core/nc/modal.test.ts` and `src-tauri/crates/gedit-nc/tests/undescribed_cycles.rs` | Heidenhain: which cycle a call runs behind a definition the code data does not describe (`CYCL DEF 380`, `G880`, `SEL CYCLE`) or cannot write out (`CYCL DEF 272`), and which numbers leave the cycle defined before. A row is the defined cycle after the line, the cycle that runs in the block, and the line. Written by hand. |
| `open-frames/cases.json` | `src/lib/core/nc/modal.test.ts` and `src-tauri/crates/gedit-nc/tests/okuma_lathe.rs` | Okuma lathe: the coordinate frames that are open behind a line with `G171`, `G151` or `G150`, each code once with the line that opened it last. A row is the line and the open frames as code and line. Written by hand. |
| `tool-list/cases.json` | `src-tauri/crates/gedit-nc/tests/tool_list_reports.rs` and `src/lib/core/profiles/toolListReports.test.ts` | Short programs the Tool List once got wrong without saying so, written for gEdit: the rows and findings of the command, and the tools of the program map. See `tool-list/README.md`. |
| `modal-states/*.json` | `src-tauri/crates/gedit-nc/tests/modal_states.rs` and `tests/unit/modalStates.slow.test.ts` | The crate's modal state after every line of every modal golden's program, and digests of its states over the owner's published programs, for the TypeScript interpreter to be held to. Written by `UPDATE_MODAL_STATES=1 cargo test --test modal_states` (and the profile index by the TypeScript test), never by hand; see `modal-states/README.md`. |
| `numberformat.cases.json` | `src/lib/core/nc/numberFormat.test.ts` and the crate's `tests/goldens.rs` | 57 `formatNumber` cases: the decimal string, the written literal `original` (or `null`, parsed through `parseNumber`), the `NumberFormatOptions` (`fmt`), `significant` (whether the decimal point is significant), the expected text and a `note`. |

## Transform and script cases

Case folders, not single files: one folder per case, discovered by the test that reads
them, so adding a case is adding a folder and nothing else. The programs in them are
synthetic and written for gEdit like everything else here. The transform cases carry no
`WRITTEN FOR GEDIT` line (`renumber/basic` apart), because `remove-comments` and
`convert-case` would rewrite it into the golden. Most script cases carry it, which is
harmless because the scripts never touch comments. `tests/unit/fixtures.test.ts` walks
`nc/` only and checks neither.

| Folder | Read by | Layout |
|---|---|---|
| `transforms/<id>/<case>/` | `src/lib/core/transforms/<id in camelCase>.test.ts` (e.g. `removeBlockNumbers.test.ts`) | `input.nc`, `options.json`, `expected.nc` (phase 1 plan §8.2). `<id>` is the `TransformDef.id`. |
| `scripts/<script>/<case>/` | the crate's `tests/scripts.rs` | `input.nc` (stdin), the golden (below), optionally `params.json` and `preceding.nc` (the part of the document above a selection, which fills `input.precedingLines`), and a `case.json` naming the profile or replacing a member of the script context. |

A script's golden has one of two shapes, decided by what the script's header declares as
its `output`:

- **a `report` script (`tool_list.py`)** writes `expected.json`: the whole stdout envelope,
  compared field for field.
- **a `replace` script (`scale_feed.py`, `scale_speed.py`)** writes `expected.nc` — the
  program text the script hands back, byte for byte — plus `envelope.json` for the rest of
  the envelope (`message` and `findings`). The text is split out because a golden of a
  transform is read by diffing it against its `input.nc`, and inside a JSON string it would
  be one escaped line with `\n` in it. The crate's `tests/scripts.rs` asserts the full
  stdout all the same: exactly `text`, `message` and `findings`.

`options.json` has one shape for every transform: it wraps the run, `{ note, profile, options }`
plus the optional members below. `note` says why the case exists, `profile` is the built-in
dialect id the case is read with, and `options` is the bare `TransformContext.options` (`{}`
for the defaults). One reader serves all eight transform tests, `tests/unit/helpers/
transformCases.ts`, and it refuses a key it does not know and a case without a note or a
profile; `tests/unit/transformCases.test.ts` walks every folder, checks the profile ids and
the layout, and holds the harness's own reader (`caseOptions` and `caseProfile` in
`tests/runtime/scenarios/m4-common.js`) to the same answer.

- **`mode`** (`block-skip` only): `add` or `remove`, which of its two transforms runs.
- **`expect`** (`renumber`, `remove-block-numbers`, `block-skip`) may name the `summary` key,
  the `skipped` lines with their severity, the `warnings` keys and the `preflight`; what it
  does not list is not checked.
- How a case places its input inside a document is part of what it tests:
  - **neither `scope` nor `firstLine`** — `input.nc` is a bare fragment with no document,
    starting at line 1: the shape most cases use.
  - **`scope: { startLine, endLine }`** — `input.nc` and `expected.nc` are the whole
    program, and the transform is handed the slice *plus the document*, exactly as
    `app/transforms.ts` does it for a selection. The test also asserts that the lines
    outside the scope are unchanged. This is the shape a selection case wants: a `GOTO`
    above the selection and a Klartext `~` block the selection starts inside are only
    visible to a run that has the document.
  - **`firstLine`** — a bare fragment and no document that starts at that line, which is
    what a headless caller hands over. Such a run must say that it could not look outside
    its own lines rather than report that it found nothing.

The `renumber` and `remove-block-numbers` cases are additionally asserted **idempotent**
(running the transform on its own `expected.nc` changes nothing) and to return an identity
`lineMap`.

129 transform cases: `renumber` 75, `block-skip` 18, `remove-block-numbers` 13,
`remove-comments` 8, `insert-spaces` 5, `convert-case` 4, `remove-empty-lines` 3,
`remove-spaces` 3.
111 script cases: `scale_feed` 53, `scale_speed` 31, `tool_list` 27. The tests discover the
folders, so `ls tests/fixtures/transforms/*/ tests/fixtures/scripts/*/` is the authority.

A case that reproduces a review finding says so: in its `note` (`renumber`,
`remove-block-numbers`), in the header of its test (the cleanups) or in the comments of the
`REQUIRED_CASES` list of its test (the scripts). Each such case is a synthetic program the
reviewer wrote to reproduce a failure — a thing the code got wrong, not a rule it already
kept.

## The machine and what it decides

These say how a **control** reads a program, which is a property of the machine and not of
the dialect (phase 2 plan AD-31). They are written from `docs/planning/syntax/` and from
the defaults of phase 2 plan §8.8. The number rules are run by both languages, and the
modal goldens by the Rust and the TypeScript interpreters and by the runtime harness; `machines/files/` is read by the TypeScript tests alone.

| File or folder | Read by | Contents |
|---|---|---|
| `machines/numbers.json` | `src/lib/core/machines/numbers.test.ts` and the crate's `tests/machine.rs` | 138 cases over the number rules of phase 2 plan §7.15, in five sets: `class` (which rule a word falls under), `value` (what its literal means in mm, inches, degrees or seconds), `writeBack` (putting a value back into the word it came from, and when that rounds), `readings` (what each preset would make of it) and `resolve` (a value only where every reading agrees). The number presets (`inputs`) are written into the file. `decls` and `profiles` name a built-in profile (`{ "profile": "<id>" }`), except `decls.okuma` and `profiles.feed-word-e`, which were written inline before the Okuma profile existed; pointing them at `okuma-osp` is a follow-up. **Both languages run the same cases**, so a rule changed on one side fails on the other. |
| `machines/files/*.json` | `src/lib/core/machines/file.test.ts` and `src/lib/stores/machines.test.ts` | The four states a real `machines.json` is found in: `valid`, `invalid-record` (one record the reader keeps verbatim at its position), `newer-version` (a `$version` gEdit must read and never write) and `broken` (valid JSON of the wrong shape — the array where the object belongs). The four `channels-*.json` (M12) hold machines with a `channels` block: `channels-valid` (the Fanuc two-path and Okuma two-turret presets), `channels-bad-pattern` (a section start that does not compile; the machine stays usable), `channels-unknown-channel` (a rule that names a path the machine does not declare) and `channels-custom` (a hand-edited three-path block with a pattern rule and a member this build does not know; it survives a save). |
| `modal/<profile>/*.json` | `src/lib/core/nc/modal.golden.test.ts` and the crate's `tests/modal.rs`; `m8-sinumerik-diamon` in the runtime harness | What is in force after each block: `about`, `input` (a program under `nc/`), an optional `machine` (the machine parameters the golden runs with) and `states`, one entry per line that asserts something. The format is in `modal/README.md`. A golden that names a `machine` needs its effective profile under `resolved/effective/`: run `UPDATE_RESOLVED=1 npx vitest run resolved` after adding it. |
| `resolved/{profiles,codes,effective}/**` | `tests/unit/resolved.test.ts`, and the crate's tests read them | What the app really builds out of `src/lib/data/**`: each profile with its parents merged in, each code database with `extends` and `remove` applied, and, per profile, `defaults.json`, one `preset-<id>.json` per number preset, one `variant-<id>-<value>.json` per variant choice, and one `k-<hash>.json` per distinct machine a golden runs with; `effective/index.json` maps each such golden (every `modal/**` file, every script `case.json` with a `machine`) to its `k-…` file. They exist so that a review reads the **result** instead of the difference, and they are regenerated with `UPDATE_RESOLVED=1 npx vitest run resolved`. |
| `templates/<codeDb>/<id>.json` | `src/lib/data/codes/templates.test.ts` | One golden per built-in template (P3.6): `{ $format: 1, codes, profile, template, values, env, expected }` — the database and profile it is rendered with, the template id, the values typed (a missing one takes the template's default), the `TemplateEnv` without the profile (`prevBlockNumber`, `numbered`, `sys`) and the exact text `renderTemplate` must return. A template added to a code database needs its golden; no template is left without one. |
| `cycleforms/<profileId>/<case>.json` | `src/lib/core/templates/cycleForm.test.ts` | Cycle-form cases (P3.8): `{ $format: 1, about, input, line, machine?, insert?, values, expected }` — a program (under `nc/` or the lines themselves), the cursor's line, the values changed in the form and the exact lines or refusal `applyCycleForm` must give. The members are in `cycleforms/README.md`. |

## Generated at run time

`tests/gen/gen-large.mjs` writes large programs to `.perf/` (gitignored). The mill
dialects are built from `f01-mill-3tools.nc` and `h01-3tools.h`, the two turning dialects
from the seed programs `OKUMA_PROGRAM` and `SINUMERIK_PROGRAM` written into the generator.
`--lines` and `--dialect` are required; without `--out` the file is
`.perf/<dialect>-<lines>.<ext>`.

```sh
node tests/gen/gen-large.mjs --lines 300000 --dialect fanuc --mb 10 --out .perf/fanuc-300k.nc
node tests/gen/gen-large.mjs --lines 1000 --dialect heidenhain --mb 50 --out .perf/klartext-50mb.h
node tests/gen/gen-large.mjs --lines 300000 --dialect okuma --mb 10 --out .perf/okuma-300k.min
node tests/gen/gen-large.mjs --lines 300000 --dialect sinumerik --mb 10 --out .perf/sinumerik-300k.mpf
```

`--lines` is the minimum line count. `--mb` is the minimum size in MiB. With both, the
moves get more words (feed, rotary axes) so the size fits the line count; if even the
longest moves are too short, the program gets more lines. `--eol lf` switches from CRLF
to LF.
