// The contradiction guard: a rewrite by a dialect's rules refuses
// to run on a program whose own text says it is written in another dialect.
//
// Detection (`detect.ts`) weighs evidence and can be wrong, and the user can choose a
// dialect by hand. Either way, Remove Comments and Renumber then rewrite the program by
// the wrong comment, string and block-number rules: under the Fanuc profile a Siemens
// `MCALL CYCLE83 (52,50,2,-4.887)` loses its arguments as a "comment", and every Klartext
// block of a `BEGIN PGM` program gets an `N10` in front of it. This module answers one
// question before any such rewrite: does the text carry something only another dialect
// writes? It is not a second detection. It never weighs, never picks the best of several
// dialects and never looks at the file name; it looks for **certain** evidence only.
//
// - A **header** decides alone: a Klartext `BEGIN PGM` block, a Sinumerik `%_N_…_MPF`
//   or `;$PATH=` line, an Okuma `$NAME.MIN%` line, a Fanuc tape start `O1234`. It is
//   looked for in the first `HEADER_LINES` non-empty lines, where a control writes it.
//   A program whose header is certain for its own dialect is never refused for a marker
//   further down: the header is the statement, a stray line is a stray line.
//   The tape start of the older Sinumerik controls, `%MPF100` or `%SPF234`, is one too (SINUMERIK
//   810M programming guide GA3, 2003, p. 15; 810/840 programming guide 401, pp. 22-24, which
//   writes `% MPF 1234`). `%MPF100 G71` would otherwise read as the first line of a Heidenhain
//   DIN/ISO program named `MPF100`; that one ends with the star of its block (`%MPF100 G71 *`).
// - A **marker** is a line only another dialect writes (a Siemens call with arguments,
//   an Okuma sequence name, a Fanuc lathe cycle with `P`/`Q`). It counts in the first
//   `GUARD_LINES` non-empty lines, and one is enough, because one is enough to be wrecked.
//
// - **Which profile of that dialect** (M9, WP9.6): Sinumerik has a turning and a milling
//   profile on one grammar, so a Siemens contradiction names the milling one when the
//   lines carry milling evidence (`M6`, `CYCLE800`, `CYCLE832`, a milling cycle) and no
//   turning evidence (the detection vetoes of the milling profile: `DIAMON`, `LIMS=`,
//   `SETMS`, `TRANSMIT`/`TRACYL`, a spindle addressed as `S1=`/`M1=`; owner decision of
//   2026-10-08), and the turning one otherwise — a mill-turn program is a
//   turning program (R2), and so is one with no evidence either way, as in detection.
//   It is a presence test, not a score. Okuma has a lathe and a machining-centre profile on
//   one grammar too (D7.1): an Okuma contradiction names the machining centre only when a
//   line carries a decisive marker of it (a tool length offset such as `G56 Z100. H1`, a
//   `G16 H0` move in machine coordinates, a drilling cycle with its return level `M52`-`M54`,
//   an area machining word) and no line a lathe word, and the lathe otherwise.
//
// "Only another dialect writes" is decided by the profile's `grammar`, the syntax family
// the comment, string and block-number rules come from (plan §7.4): a user profile that
// extends Sinumerik reads `;` as Sinumerik does, so a Sinumerik program is its own. Where
// a marker is also valid in one other grammar, that grammar is spared (`$` at the start of
// a Sinumerik line is a system variable; `CR=` is an Okuma `G303` word too).
//
// Cost: the header lines plus at most `GUARD_LINES` non-empty lines, each tried against a
// fixed list of anchored patterns — the same bound as detection, and it stops at the
// first hit; a Siemens or Okuma contradiction adds one pass over the same lines for the milling
// or turning choice. Deterministic: the answer depends on the text and the grammar only.

import type { Msg } from '$lib/app/types';
import type { CompiledProfile, Profile } from './types';

/** How many non-empty lines are scanned for a marker (detection's bound, `MAX_SNIFF_LINES`). */
export const GUARD_LINES = 400;

/** How many leading non-empty lines may carry a header. */
export const HEADER_LINES = 5;

/**
 * The most lines read to find `GUARD_LINES` non-empty ones: a file that opens with
 * thousands of empty lines is not scanned to its end.
 */
export const GUARD_READ_LIMIT = 20_000;

/** The syntax family of a profile (plan §7.4): what its comments, strings and numbers are. */
export type Grammar = Profile['grammar'];

/** What the guard found: the dialect the text is written in, and the line that says so. */
export interface Contradiction {
  /** The syntax family the evidence belongs to. */
  grammar: Grammar;
  /**
   * The built-in profile a user most likely wants instead. For a Siemens or an Okuma program
   * it is the milling or the turning profile, by the evidence of the scanned lines (M9, D7.1).
   */
  likely: string;
  /** Its short name, as the dialect picker shows it (data, untranslated). */
  dialect: string;
  /** 1-based line of the evidence, counted over the lines handed in. */
  line: number;
  /** The evidence as written, cut to `EVIDENCE_CHARS`. */
  text: string;
  /** A header (decides alone) or a marker line. */
  kind: 'header' | 'marker';
}

/** How much of the evidence the message quotes. */
export const EVIDENCE_CHARS = 32;

interface Evidence {
  grammar: Grammar;
  likely: string;
  dialect: string;
  kind: 'header' | 'marker';
  re: RegExp;
  /** Grammars on which the same text is valid too, so it contradicts nothing there. */
  spares?: readonly Grammar[];
  /** Evidence against these grammars alone: elsewhere the same text proves nothing. */
  only?: readonly Grammar[];
}

const KLARTEXT = { grammar: 'klartext', likely: 'heidenhain-klartext', dialect: 'Heidenhain' } as const;
/** The G-code language of the same controls (D7.4), a grammar of its own. */
const HEIDENHAIN_ISO = { grammar: 'heidenhain-iso', likely: 'heidenhain-iso', dialect: 'TNC DIN/ISO' } as const;
const SINUMERIK = { grammar: 'sinumerik', likely: 'sinumerik', dialect: 'Sinumerik' } as const;
/** The milling profile of the Sinumerik grammar (M9, R2); see `siemensProfileOf`. */
const SINUMERIK_MILL = 'sinumerik-mill';
const OKUMA = { grammar: 'okuma', likely: 'okuma-osp', dialect: 'Okuma' } as const;
/** The machining-centre profile of the Okuma grammar (D7.1); see `okumaProfileOf`. */
const OKUMA_MILL = 'okuma-osp-mill';
const FANUC = { grammar: 'iso', likely: 'fanuc-gcode', dialect: 'Fanuc' } as const;
const FANUC_LATHE = { grammar: 'iso', likely: 'fanuc-lathe', dialect: 'Fanuc' } as const;
/** Fagor CNC 8065 and 8070 (D7.7); the milling profile is the only one. */
const FAGOR = { grammar: 'fagor', likely: 'fagor-8065', dialect: 'Fagor' } as const;

/**
 * The evidence, tried in this order. Every pattern is anchored at the line start and reads
 * the line once (no pattern tries every position of a long line). `[^(;]*` in front of a
 * marker keeps it out of a Fanuc or Okuma `( … )` comment and a Siemens or Klartext `;`
 * comment, whichever dialect the program is read with: a note that mentions `CYCLE800(` is
 * not a call.
 *
 * Flags: `i`, like the profiles (`compileProfile` adds it unless a profile is case
 * sensitive; all five built-ins are not).
 */
const EVIDENCE: readonly Evidence[] = [
  // Headers.
  { ...KLARTEXT, kind: 'header', re: /^\d+[ \t]+BEGIN[ \t]+PGM[ \t]+\S+[ \t]+(?:MM|INCH)(?![A-Z0-9_])/i },
  // `%NAME G71 *`: the program name and the unit in one line. No other dialect writes it; a
  // Siemens `%_N_` name is left out all the same, and so is `%MPF100` without the star.
  { ...HEIDENHAIN_ISO, kind: 'header', re: /^%[ \t]*(?!_N_)(?!(?:MPF|SPF)\d+[ \t][^*]*$)[^\s;*(%]+[ \t]+G7[01](?!\d)(?:[ \t]*G50)?[ \t]*\*?[ \t]*(?:;.*)?$/i },
  { ...SINUMERIK, kind: 'header', re: /^%_N_\w+_(?:MPF|SPF)(?![A-Z0-9])/i },
  { ...SINUMERIK, kind: 'header', re: /^;\$PATH=/i },
  // (a Fagor program may name itself the same way)
  { ...SINUMERIK, kind: 'header', re: /^%[ \t]*(?:MPF|SPF)[ \t]*\d+(?![A-Z0-9_])[^*]*$/i, spares: ['fagor'] },
  { ...OKUMA, kind: 'header', re: /^\$[\w-]+\.(?:MIN|SUB|SSB|SDF)%/i },
  // A Fanuc tape starts with its program number; Okuma writes the same line. The older
  // `:1234` form stands alone on its line (a comment may follow): `:20 G1 X10` is a
  // Sinumerik main block (M9, `mainPrefix`), not a program number.
  { ...FANUC, kind: 'header', re: /^O\d{1,8}(?![\d.])/i, spares: ['okuma'] },
  { ...FANUC, kind: 'header', re: /^:\d{1,8}[ \t]*(?:\(.*)?$/i, spares: ['okuma', 'sinumerik'] },

  // Klartext: a block number, a blank and a Klartext statement; no other dialect starts a
  // line with a bare number.
  {
    ...KLARTEXT,
    kind: 'marker',
    re: /^\d+[ \t]+(?:L|LN|LP|CC|CR|CT|CP|RND|CHF|APPR|DEP|LBL|TOOL[ \t]+CALL|CYCL[ \t]+(?:DEF|CALL)|END[ \t]+PGM|BLK[ \t]+FORM)(?![A-Z0-9_])/i,
  },
  // Heidenhain DIN/ISO, for a piece of a program without its first line: the last block (its
  // name stands behind the block number), a cycle with its Q words, a Q parameter function with
  // its `P01`, a label that is called with its repeats (`L4,3`), and a label that is set in a
  // block closed by the star. A plain `G98 L2` or a star at the end of a line is no evidence:
  // Fanuc programs may hold both.
  { ...HEIDENHAIN_ISO, kind: 'marker', re: /^N\d+[ \t]*%[ \t]*[^\s;*(%]+[ \t]+G7[01](?!\d)/i },
  { ...HEIDENHAIN_ISO, kind: 'marker', re: /^[^(;"]*(?<![A-Z])G[24]\d\d(?!\d)[^(;="]*(?<![A-Z])Q\d{3}[ \t]*=/i },
  {
    ...HEIDENHAIN_ISO,
    kind: 'marker',
    re: /^[^(;"]*(?<![A-Z])D\d{1,2}[ \t]*(?:Q[LRS]?\d+[ \t]*P01(?!\d)|P01(?!\d)[^(;]*(?<![A-Z])P02(?!\d))/i,
  },
  { ...HEIDENHAIN_ISO, kind: 'marker', re: /^(?:N\d+[ \t]*)?L[ \t]*(?:\d+|"[^"]*")[ \t]*,[ \t]*\d+[ \t]*(?:[*;]|$)/i },
  { ...HEIDENHAIN_ISO, kind: 'marker', re: /^(?:N\d+[ \t]*)?G98[ \t]*L[ \t]*(?:\d+|"[^"]*")[ \t]*\*/i },
  // Sinumerik: calls with arguments, absolute/incremental value functions, operator
  // messages and tool names as strings, arc radii and transformations.
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])CYCLE\d+[ \t]*\(/i },
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*=[ \t]*(?:AC|IC|DC|ACP|ACN)[ \t]*\(/i },
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])MSG[ \t]*\([ \t]*"/i },
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])T\d*[ \t]*=[ \t]*"/i },
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$#])(?:MCALL|TRAORI|TRAFOOF|WORKPIECE[ \t]*\()/i },
  { ...SINUMERIK, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])CR[ \t]*=/i, spares: ['okuma'] },
  // Okuma: sequence names (a Sinumerik line may start with a command such as `NORM`), LAP
  // calls by name, subprogram calls (Sinumerik has `CALL` too) and returns, the `$`
  // continuation line (a Sinumerik line may start with a `$` system variable)…
  { ...OKUMA, kind: 'marker', re: /^[ \t]*(?:\/[ \t]*)?N[A-Z][A-Z0-9]{0,4}(?=[ \t]|$)/i, spares: ['sinumerik', 'fagor'] },
  { ...OKUMA, kind: 'marker', re: /^[^(;]*(?<![A-Z])G0*8[5-8][ \t]*N[A-Z][A-Z0-9]{0,3}(?![A-Z0-9])/i, spares: ['fagor'] },
  { ...OKUMA, kind: 'marker', re: /^[^(;]*(?<![A-Z])(?:CALL|MODIN)[ \t]+O[A-Z0-9]{1,4}(?![A-Z0-9_])/i, spares: ['sinumerik', 'fagor'] },
  { ...OKUMA, kind: 'marker', re: /^[ \t]*(?:N\w+[ \t]+)?(?:RTS|MODOUT)(?![A-Z0-9])/i },
  // (the two `$` forms are exactly the `detect.content` rules of `okuma-osp.json`: letter-value
  // words after the `$`, with or without a blank — a `$ <text>` comment line of another ISO
  // dialect is none of them, M12.5)
  {
    ...OKUMA,
    kind: 'marker',
    re: /^\$(?:[A-Z]{1,2}[ \t]*=?[ \t]*[-+]?(?:\d+(?:\.\d*)?|\.\d+)[ \t]*)+(?:\(.*)?$/i,
    spares: ['sinumerik'],
  },
  {
    ...OKUMA,
    kind: 'marker',
    re: /^\$[ \t]+(?:[A-Z]{1,2}[ \t]*=?[ \t]*[-+]?(?:\d+(?:\.\d*)?|\.\d+)[ \t]*)+(?:\(.*)?$/i,
    spares: ['sinumerik'],
  },
  // …its work coordinate systems (`G15 H2` modal, `G16 H3` for one block: on a Fanuc
  // control `G15`/`G16` are polar coordinates and take no `H`), the machining centre's
  // tool length offset `G56 H` (a Fanuc `G56` is a work offset, and its `H` belongs to a
  // `G43`/`G44` in the same block), and the live-tool speed `SB=` (Fanuc has no `=` word
  // but its `#` variables; a Siemens program may name a variable `SB`)…
  // (Heidenhain DIN/ISO writes a polar arc `G15 H+30`; without its sign it looks the same)
  { ...OKUMA, kind: 'marker', re: /^[^(;]*(?<![A-Z])G0*1[56][ \t]*H\d/i, spares: ['heidenhain-iso'] },
  { ...OKUMA, kind: 'marker', re: /^(?![^(;]*(?<![A-Z])G0*4[34](?![\d.]))[^(;]*(?<![A-Z])G0*56[ \t]*H\d/i, spares: ['fagor'] },
  { ...OKUMA, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])SB[ \t]*=/i, spares: ['sinumerik'] },
  // …and its G71/G72 thread cycle, which carries a thread height H and a first cut D and
  // no P: a Fanuc G71/G72 is a roughing cycle, and a feed script would take its lead for
  // a feed.
  {
    ...OKUMA,
    kind: 'marker',
    re: /^(?=[^(;]*(?<![A-Z])H[-+]?[.\d])(?=[^(;]*(?<![A-Z])D[-+]?[.\d])(?![^(;]*(?<![A-Z])P[-+]?[.\d])[^(;]*(?<![A-Z])G0*7[12](?![\d.])/i,
    // On Fagor `G71` is millimetres, `D` the tool offset and `H` a signal to the machine.
    spares: ['fagor'],
  },
  // Fanuc: a lathe cycle that names its contour by P and Q (Okuma's G71/G72 are thread
  // cycles and take neither), and macro variables.
  {
    ...FANUC_LATHE,
    kind: 'marker',
    re: /^(?=[^(;]*(?<![A-Z])P[ \t]*\d)(?=[^(;]*(?<![A-Z])Q[ \t]*\d)[^(;]*(?<![A-Z])G0*7[0-2](?![\d.])/i,
    spares: ['fagor'],
  },
  { ...FANUC, kind: 'marker', re: /^[^(;]*(?<![A-Z0-9_$])#\d+[ \t]*=/i },
  // A short Fanuc piece, without its program number, read with the Heidenhain DIN/ISO dialect. Each
  // of these a TNC cannot write (TNC 640 DIN/ISO programming guide, 2019, overview of the G codes,
  // pp. 587-589): no G code has a point (`G54.1`); `M98` completes an open contour and takes no
  // program `P` of three digits or more (`P01` is a word of a `D` function); `G43` and `G44` correct
  // the radius on a `G07` move, where no `H` (the polar angle) stands without a polar `G` code; `G28`
  // is the mirror image and names axes without a value.
  { ...FANUC, kind: 'marker', re: /^[^(;"]*(?<![A-Z])G54\.1[ \t]*P\d/i, only: ['heidenhain-iso'] },
  { ...FANUC, kind: 'marker', re: /^[^(;"]*(?<![A-Z])M0*98[ \t]*P\d{3,}/i, only: ['heidenhain-iso'] },
  {
    ...FANUC,
    kind: 'marker',
    re: /^(?![^(;"]*(?<![A-Z])G1[0-356](?!\d))(?=[^(;"]*(?<![A-Z])H\d+(?![\d.,]))[^(;"]*(?<![A-Z])G0*4[34](?:\.[45])?(?![\d.])/i,
    only: ['heidenhain-iso'],
  },
  { ...FANUC, kind: 'marker', re: /^[^(;"]*(?<![A-Z])G0*28[ \t]*[XYZ][ \t]*[-+]?\.?\d/i, only: ['heidenhain-iso'] },
  { ...FANUC_LATHE, kind: 'marker', re: /^[^(;"]*(?<![A-Z])G0*28[ \t]*[UW][ \t]*[-+]?\.?\d/i, only: ['heidenhain-iso'] },
  // Fagor (D7.7): exactly the `detect.content` rules of `fagor-8065.json`. A flow word (`$IF`), a
  // statement (`#MSG`), a local subroutine (`%L NAME`), a system variable (`V.A.ORGT[1].X`), an origin or
  // a radius written with `=`, and an M function for one spindle (`M3.S1`).
  { ...FAGOR, kind: 'marker', re: /^[^(;"]*(?<![A-Z0-9_$])\$(?:ENDSWITCH|CONTINUE|ENDWHILE|DEFAULT|ELSEIF|ENDFOR|SWITCH|BREAK|ENDDO|ENDIF|WHILE|CASE|ELSE|GOTO|FOR|DO|IF)(?![A-Z0-9_\[=])/i },
  { ...FAGOR, kind: 'marker', re: /^[^(;"]*(?<![A-Z0-9_$#[])#(?:WARNINGSTOP|RETDSBLK|ROUNDPAR|TANGCTRL|TANGFEED|ASPLINE|COMMENT|CONTJOG|TFOLLOW|WARNING|DELETE|DFHOLD|EFHOLD|FOLLOW|INCJOG|MASTER|PWMOUT|RENAME|SELECT|SIGNAL|SPLINE|SWTOUT|UNLINK|UNPARK|UNSYNC|VIRTAX|ABORT|ANGAX|CLEAR|DSBLK|DSTOP|ERROR|ESBLK|ESTOP|EXBLK|FLUSH|MCALL|MDOFF|PCALL|PROBE|REPOS|SCALE|SERVO|SLOPE|TSYNC|AXIS|CALL|DGWZ|EXEC|FACE|FREE|INIT|LINK|MEET|MOVE|PARK|PATH|POLY|RTCP|SYNC|TCAM|TIME|TOOL|WAIT|ACS|CAM|CAX|CYL|DEF|HSC|KIN|MCS|MPG|MSG|RET|RPT|SET|TLC|CD|CS)(?!\s*=)(?![A-Z0-9_])/i },
  { ...FAGOR, kind: 'marker', re: /^%L\s+[A-Z0-9]/i },
  { ...FAGOR, kind: 'marker', re: /^[^(;"]*(?<![A-Z0-9_$.])V\.(?:\[[^\]]*\]\.)?(?:MPMAN|MPA|MPG|MPK|MPM|MTB|PLC|SP|TM|A|C|E|G|P|S)\.[A-Z]/i },
  { ...FAGOR, kind: 'marker', re: /^[^(;"]*(?<![A-Z0-9_$])G(?:159|263)\s*=\s*[\dP\[.]/i },
  { ...FAGOR, kind: 'marker', re: /^[^(;"]*(?<![A-Z0-9_$])M(?:0?[345]|19|4[1-4])\.S\d?(?![A-Z0-9_])/i },
];

/**
 * Siemens turning evidence (any of it makes a program a turning one, mill-turn included):
 * exactly the `detect.vetoes` of `sinumerik-mill.json` (M9 NC review F3) — diameter
 * programming on (`DIAMON`, `DIAM90`), the speed limit of constant cutting speed (`LIMS=`),
 * `SETMS`, the mill-turn transformations and a spindle addressed by number. Owner decision
 * of 2026-10-08 (§7.16 #101): the guard uses the same rules as detection, so `G96`/`G97`
 * and `DIAMOF`, which a milling program may write too, no longer make it a turning one, and
 * a Siemens mill that writes `G97 S…` is not suggested the turning profile.
 * `contradiction.test.ts` holds the two to the same answers.
 */
const SIEMENS_TURNING =
  /(?<![A-Z0-9_$])(?:DIAM(?:ON|90)(?![A-Z0-9_])|LIMS[ \t]*=|SETMS(?![A-Z0-9_])|TRANSMIT(?![A-Z0-9_])|TRACYL(?![A-Z0-9_])|[MS]\d+[ \t]*=)/i;

/**
 * Siemens milling evidence: the `M6` tool change, the swivel and high-speed cycles and the
 * milling cycles of the technology table (the milling markers of `sinumerik-mill.json`).
 */
const SIEMENS_MILLING =
  /(?<![A-Z0-9_$])(?:M0*6(?![\d.]|[ \t]*=)|(?:CYCLE(?:800|832|6[0134]|7[026-9]|899)|POCKET[34]|SLOT[12]|LONGHOLE)(?![A-Z0-9_]))/i;

/** A Siemens line without its `;` comment and its strings, which say nothing about the machine. */
function siemensCode(line: string): string {
  let out = '';
  let quoted = false;
  for (const c of line) {
    if (c === '"') {
      quoted = !quoted;
      continue;
    }
    if (quoted) continue;
    if (c === ';') break;
    out += c;
  }
  return out;
}

/**
 * The Sinumerik profile a Siemens program wants: `sinumerik-mill` when the scanned lines
 * carry milling evidence and no turning evidence, `sinumerik` otherwise (a mill-turn
 * program, and one with no evidence either way, are turning programs, R2).
 */
function siemensProfileOf(lines: readonly string[]): string {
  let milling = false;
  let nonEmpty = 0;
  for (let i = 0; i < lines.length && nonEmpty < GUARD_LINES; i++) {
    const line = lines[i].trim();
    if (line === '') continue;
    nonEmpty++;
    const code = siemensCode(line);
    if (SIEMENS_TURNING.test(code)) return SINUMERIK.likely;
    if (!milling && SIEMENS_MILLING.test(code)) milling = true;
  }
  return milling ? SINUMERIK_MILL : SINUMERIK.likely;
}

/**
 * Okuma lathe evidence (any of it makes a program a lathe one): exactly the `detect.vetoes`
 * of `okuma-osp-mill.json` that name a lathe word, `(` comments left out: a six-digit `T`,
 * `G96 S` (verify: on the machining centre `G96` sets a local coordinate system and its words
 * are not described), a LAP call, the speed limit `G50 S`, the driven-tool speed `SB=`, an arc
 * with the radius `L` and the lathe's thread and tapping cycles (syntax-okuma-mc.md §11.2).
 *
 * Three of them have a legal milling look-alike that must not count. `G85 NCYL` and `NOEX` are
 * commands in a drilling cycle, not a contour name. `G50` with another G code or a spindle
 * start is "scaling off" (`G17 G40 G80 G50 S5000`). `SB` is a free name for a local variable,
 * so `SB=5` counts only beside `M12`-`M14`, a G code or an axis word, and never in a `CALL`, a
 * `MODIN` or a macro G code, which hand variables over.
 * `contradiction.test.ts` holds the two to the same answers.
 */
const OKUMA_LATHE: readonly RegExp[] = [
  /^[^(]*(?<![A-Z])(?:T\d{6}(?!\d)|G0*96[ \t]*S\d|G0*8[5-8][ \t]*N(?!(?:CYL|OEX|MSG)(?![A-Z0-9]))[A-Z0-9]{1,4}(?![A-Z0-9]))/i,
  /^(?![^(]*(?<![A-Z])(?:G(?!0*50(?![\d.]))\d|M0*[34](?![\d.])))[^(]*(?<![A-Z])G0*50[ \t]*S\d/i,
  /^(?![^(]*(?<![A-Z])(?:CALL|MODIN)(?![A-Z]))(?=[^(]*(?<![A-Z])SB[ \t]*=)(?:(?=[^(]*(?<![A-Z])M0*1[234](?![\d.]))|(?![^(]*(?<![A-Z])G0*(?:10[1-9]|11\d|120|3\d\d)(?![\d.]))[^(]*(?<![A-Z])(?:G\d|[XYZC][-+]?[.\d]))/i,
  /^(?=[^(]*(?<![A-Z])L[-+]?[.\d])[^(]*(?<![A-Z])G0*[23](?![\d.])/i,
  /^(?=[^(]*(?<![A-Z])H[-+]?[.\d])(?=[^(]*(?<![A-Z])D[-+]?[.\d])(?![^(]*(?<![A-Z])P[-+]?[.\d])[^(]*(?<![A-Z])G0*7[12](?![\d.])/i,
  /^(?=[^(]*(?<![A-Z])K[-+]?[.\d])[^(]*(?<![A-Z])G0*7[78](?![\d.])/i,
];

/**
 * Okuma machining-centre evidence against the lathe (syntax-okuma-mc.md §11.1), and exactly
 * the kinds of line `okuma-osp-mill.json` scores above `okuma-osp.json`: a tool length offset
 * `G54`-`G59` with `H` anywhere in the block and no `G43`/`G44`, `G16` with `H0` and an axis,
 * a drilling cycle with `R` and its return level, an area machining word or `OMIT R`. The hole
 * patterns (`BHC`, `GRDX`, `LAA`, …) are none: the P300 lathe has them too (LG32-164 ch. 41).
 * Detection also counts a block name of five characters, which a lathe does not take; it is no
 * marker here.
 */
const OKUMA_MILLING: readonly RegExp[] = [
  /^(?![^(]*(?<![A-Z])G0*4[34](?![\d.]))(?=[^(]*(?<![A-Z])G0*5[4-9](?![\d.]))[^(]*(?<![A-Z])H(?:\d{1,3}(?![\d.]|[ \t]*=)|[ \t]*=)/i,
  /^(?![^(]*(?<![A-Z])G0*4[34](?![\d.]))(?=[^(]*(?<![A-Z])[XYZUVWABC](?:[-+]?[.\d]|[ \t]*=))(?=[^(]*(?<![A-Z])G0*16(?![\d.]))[^(]*(?<![A-Z])H0+(?![\d.])/i,
  /^(?=[^(]*(?<![A-Z])M0*5[2-4](?!\d))(?=[^(]*(?<![A-Z])R[-+]?[.\d])[^(]*(?<![A-Z])G0*(?:7[346]|8[1-79])(?![\d.])/i,
  /^[^(;"]*(?<![A-Z0-9_$])(?:(?:FMIL[RF]|PMILR?|RMIL[OI])[ \t]+[XYZIJKPQRDF][ \t]*(?:[-+]?[.\d]|=)|OMIT[ \t]+R\d)/i,
];

/**
 * The Okuma profile an Okuma program wants: `okuma-osp-mill` when a scanned line carries a
 * decisive machining-centre marker and none a lathe word, `okuma-osp` otherwise. `G15 H`,
 * `T1 M6` and `G17` decide nothing: lathes write them too.
 */
function okumaProfileOf(lines: readonly string[]): string {
  let milling = false;
  let nonEmpty = 0;
  for (let i = 0; i < lines.length && nonEmpty < GUARD_LINES; i++) {
    const line = lines[i].trim();
    if (line === '') continue;
    nonEmpty++;
    if (OKUMA_LATHE.some((re) => re.test(line))) return OKUMA.likely;
    if (!milling && OKUMA_MILLING.some((re) => re.test(line))) milling = true;
  }
  return milling ? OKUMA_MILL : OKUMA.likely;
}

/** The built-in profile to name for `evidence`: two dialects have a milling and a turning one. */
function likelyProfileOf(evidence: Evidence, lines: readonly string[]): string {
  if (evidence.grammar === SINUMERIK.grammar) return siemensProfileOf(lines);
  if (evidence.grammar === OKUMA.grammar) return okumaProfileOf(lines);
  return evidence.likely;
}

/** Whether `evidence` says the text is not written in `grammar`. */
function contradicts(evidence: Evidence, grammar: Grammar): boolean {
  if (evidence.only !== undefined && !evidence.only.includes(grammar)) return false;
  return evidence.grammar !== grammar && !(evidence.spares ?? []).includes(grammar);
}

function quote(line: string): string {
  return line.length <= EVIDENCE_CHARS ? line : `${line.slice(0, EVIDENCE_CHARS - 1)}…`;
}

/**
 * The first certain evidence in `lines` that the text is not written in `cp`'s dialect, or
 * `null`. `lines` are the document's first lines, in order; line numbers count from 1 over
 * them, empty lines included. More lines than the scan needs are ignored.
 */
export function findContradiction(cp: CompiledProfile, lines: readonly string[]): Contradiction | null {
  const grammar = cp.profile.grammar;
  let nonEmpty = 0;
  let ownHeader = false;

  for (let i = 0; i < lines.length && nonEmpty < GUARD_LINES; i++) {
    const line = lines[i].trim();
    if (line === '') continue;
    nonEmpty++;
    const inHeader = nonEmpty <= HEADER_LINES;

    for (const evidence of EVIDENCE) {
      if (evidence.kind === 'header' && !inHeader) continue;
      if (evidence.kind === 'marker' && ownHeader) continue;
      if (!evidence.re.test(line)) continue;
      if (!contradicts(evidence, grammar)) {
        // The program states its own dialect: markers further down do not overrule it. A
        // header two dialects write (`O1234`) states neither.
        if (evidence.kind === 'header' && evidence.grammar === grammar && !evidence.spares) ownHeader = true;
        continue;
      }
      return {
        grammar: evidence.grammar,
        likely: likelyProfileOf(evidence, lines),
        dialect: evidence.dialect,
        line: i + 1,
        text: quote(line),
        kind: evidence.kind,
      };
    }
  }
  return null;
}

/**
 * The document's first lines, read in chunks until the scan has what it needs: a 10 MB
 * program is never read whole. `read(first, last)` is 1-based and inclusive, like
 * `EditorService.getLines`.
 */
export function leadingLines(read: (first: number, last: number) => string[], lineCount: number): string[] {
  const out: string[] = [];
  let nonEmpty = 0;
  const chunk = GUARD_LINES * 2;
  for (let first = 1; first <= lineCount && nonEmpty < GUARD_LINES && out.length < GUARD_READ_LIMIT; first += chunk) {
    const last = Math.min(lineCount, first + chunk - 1);
    for (const line of read(first, last)) {
      out.push(line);
      if (line.trim() !== '') nonEmpty++;
    }
  }
  return out;
}

/**
 * The transforms whose rewrite depends on the dialect's comment, string or block-number
 * syntax, by `TransformDef.id`. Each one refuses on a contradicted program:
 *
 * - `remove-comments`: what a comment is (`( … )` or `;`) is the dialect's.
 * - `renumber`, `remove-block-numbers`: what a block number is (`N10`, a Klartext leading
 *   integer, an Okuma sequence name) and which words point at one.
 * - `insert-spaces`, `remove-spaces`: where a word ends, and that strings and comments
 *   are left alone.
 * - `convert-case`: that strings (Siemens tool names) and, on request, comments keep
 *   their case.
 * - `block-skip-add`, `block-skip-remove`: where the mark stands (in front of an Okuma
 *   sequence name, behind a Klartext block number) and which text is a block number.
 *
 * `remove-empty-lines` is not guarded: an empty line is empty in every dialect, and the
 * transform reads nothing else.
 */
export const GUARDED_TRANSFORMS: ReadonlySet<string> = new Set([
  'remove-comments',
  'renumber',
  'remove-block-numbers',
  'insert-spaces',
  'remove-spaces',
  'convert-case',
  'block-skip-add',
  'block-skip-remove',
]);

/**
 * Whether a script run with this header `output` is guarded. A script reads the program
 * through the profile it is handed (it never detects one itself), so its result is only as
 * right as the dialect: `replace` writes that result over the program, `new-document`
 * hands it over as a program. `panel` and `report` only show something and change no text.
 */
export function guardsScriptOutput(output: string | undefined): boolean {
  return output === 'replace' || output === 'new-document';
}

/**
 * D7.6: `G290` or `G291` alone in its block, which switches a Siemens control between its own language
 * and its ISO dialect (ISO turning, 840D sl / 828D, 2012, p. 8). A program that holds one is written
 * for both, so neither Fanuc nor Sinumerik reads all of it and there is no dialect to advise.
 */
const LANGUAGE_SWITCH = /^\s*(?:(?:\/\s*\d?|N\d+)\s*)*(G0*29[01])\s*(?:[;(].*)?$/i;

/** The first language switch of the program, when `found` sets Fanuc against Sinumerik. */
function languageSwitch(cp: CompiledProfile, found: Contradiction, lines: readonly string[]): { code: string; line: number } | null {
  const between = [cp.profile.grammar, found.grammar];
  if (!between.includes(FANUC.grammar) || !between.includes(SINUMERIK.grammar)) return null;
  for (let i = 0; i < lines.length; i++) {
    const code = lines[i].includes('29') ? LANGUAGE_SWITCH.exec(lines[i])?.[1] : undefined;
    if (code !== undefined) return { code, line: i + 1 };
  }
  return null;
}

/** The i18n keys the refusal uses, one per namespace that shows it. */
export const CONTRADICTION_KEYS = {
  transforms: 'transforms.contradiction',
  scripts: 'scripts.contradiction',
} as const;

/**
 * The refusal for a rewrite named `action` (the transform's title or the script's label)
 * under `cp`, or `null` when the program does not contradict its dialect. `ns` picks the
 * namespace of the message: the transform runner's or the script runner's.
 */
export function contradictionRefusal(
  cp: CompiledProfile,
  read: (first: number, last: number) => string[],
  lineCount: number,
  action: string,
  ns: keyof typeof CONTRADICTION_KEYS,
): Msg | null {
  const found = findContradiction(cp, leadingLines(read, lineCount));
  if (found === null) return null;
  const params = { action, profile: cp.profile.name, likely: found.dialect, line: found.line, evidence: found.text };
  const switched = languageSwitch(cp, found, read(1, lineCount));
  if (switched === null) return { key: CONTRADICTION_KEYS[ns], params };
  return { key: `${CONTRADICTION_KEYS[ns]}Iso`, params: { ...params, code: switched.code, codeLine: switched.line } };
}
