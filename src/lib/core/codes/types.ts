// The code database contract (plan §7.4; file format: `docs/planning/code-assistant.md`,
// "Code database format", without `templates` in P1). Written by the M3 prelude (P3);
// binding. Phase 3 (P3b prelude): `templates` (read by `core/templates/load.ts`) and
// `CodeEntry.blocks`.
//
// One database per dialect, in `$lib/data/codes/<dialect>.json`. A profile points at its
// database with `profile.codes`, so several profiles can share one (a Fanuc mill and a
// Fanuc lathe profile, later on).
//
// Content rules (WP3.3 writes the data, `code-assistant.md` "Authoring rules"):
//   - Every label and description is written in our own words, short and factual. Text is
//     never copied from a control manual, and no commercial editor is named.
//   - P1 covers the CAM-output subset of `docs/planning/syntax/`. A missing code is shown
//     as unknown, never guessed.
//   - An entry we are not sure about carries `verify: true`; it stays out of hover until
//     it is confirmed.

import type { NumberClass } from '$lib/core/machines/types';
import type { TemplateDef } from '$lib/core/templates/types';

/**
 * One word that belongs to a code, e.g. `Z` of `G81` or `Q201` of `CYCL DEF 200`.
 * The same shape serves template parameters and script parameters (§7.5), so one form
 * engine renders all three.
 */
export interface CodeParam {
  /** The address letter or the Klartext Q parameter, e.g. `'Z'`, `'Q201'`. */
  address: string;
  label: string;
  required?: boolean;
  min?: number;
  max?: number;
  /**
   * P6, AD-31. How a value of this parameter is read. It wins over every other rule,
   * because a cycle parameter is often the one place a control breaks its own convention.
   *
   * Absent: the value is read by the address's class. `'increment'`: a whole number of
   * least increments whatever the address suggests (the µm depths and pecks of §8.2).
   * `'count'`: a plain integer no reading touches — dwell counts, repeat counts `K`/`L`,
   * block and program numbers.
   *
   * The complete list per code is the table in §8.2 of the plan, which WP6.2 writes from
   * and the G10 review reads first.
   *
   * `'feed'` (T210, owner rule of 2026-10-27: "a value is treated as a feed only when the data
   * marks it"): the parameter is a **feed rate** whose unit is not fixed by the code — the
   * feed unit in force, or the control's own unit for a cycle feed (`F` of Fanuc `G81`,
   * Klartext `Q206`, Sinumerik `_FFP1`). It is a marker only: every number reader reads such a
   * parameter as if it declared no unit (`numberClassOf`, `number_class_of` in the Rust crate's `machine.rs`), so the
   * value is read exactly as before. What reads it is the feed question of the built-in commands (Scale
   * feed rates lists a marked cycle feed it leaves alone). A parameter whose unit is fixed says
   * so with `'feedPerMin'` (Okuma `G101`) and is a feed too; `'feedPerRev'` is the thread
   * **lead** and no feed. A parameter that only speaks of a feed (a feed factor, a percentage
   * of a feed, the point where a feed starts) is not marked.
   */
  unit?: NumberClass | 'increment' | 'count' | 'feed';
  /**
   * B1 (NC-06). Only with `unit: 'count'`: the value is read as written like a count, never
   * converted, but it is a **real number**, not a whole one (the Euler angles `I`/`J`/`K` of
   * Fanuc `G68.2`, the tool direction of `G43.5`, the knot and weight of `G6.2`). Every check
   * that asks for a whole number (the inspector's edit, the cycle form, a template made from a
   * selection) lets decimals through. The scripts need no change: they never test whole-ness.
   */
  decimals?: boolean;
  /**
   * P10 (roadmap R8, accepted 2026-10-01; plan §7.2, §7.16 #106). What this parameter is to a
   * program shift (address arithmetic, WP10.4), stated per parameter so that nothing is
   * guessed from its name:
   *   - `'tool-axis'`: an **absolute** coordinate on the tool axis — the hole's reference
   *     plane, retraction plane, surface or depth (Fanuc mill `R` under `G90`, Klartext
   *     `Q203`, Sinumerik `RTP`, `RFP`, `DP`, `FDEP`). A shift on the tool axis moves it with
   *     the axis words. The tool axis is `Z` while the plane in force is `XY`; in any other
   *     plane, or an unknown one, the call is refused (Fanuc's drilling axis is a parameter
   *     there, a Sinumerik cycle can select its own).
   *   - `'none'`: reviewed, and no absolute position — a distance from another value, a feed,
   *     a dwell, a count, a direction (Klartext `Q200`, `Q201`, Sinumerik `SDIS`, `DPR`).
   *   - `'other'`: an absolute position the role does not cover (a point in the working
   *     plane, a pivot, a point of a rotated frame, a coordinate that adds to the one of
   *     another block). The block is refused and listed whenever the entry has one.
   *   - `'mode'`: a mode argument that can change whether, or on which axis, the other
   *     parameters are positions (Sinumerik `_DMODE`, `_AMODE`, `_GMODE`, `_AXN`). Absent,
   *     empty or `0` keeps the documented reading; any other value refuses the call.
   * Absent: **not reviewed**. A cycle call that writes a parameter without a role, or an
   * argument its entry does not describe, is refused and listed; an axis word is an axis
   * word unless its own parameter says `'other'`. Read through `positionOf` (`lookup.ts`) /
   * `position_of` (the Rust crate's `modal.rs`); the G10 table lists every role.
   */
  position?: 'tool-axis' | 'none' | 'other' | 'mode';
  /**
   * M10 review (NC-3). The parameter is a **coordinate of this axis** (an axis of the
   * profile's `addresses.axes`), read in the distance mode in force like the axis word
   * itself: the intermediate point `I1=`, `J1=`, `K1=` of the Sinumerik `CIP` arc (`X`, `Y`,
   * `Z`). Address arithmetic moves it with its axis, so the three points of the arc stay one
   * circle. Absent: the parameter is no coordinate of an axis.
   */
  axis?: string;
  /**
   * P11 (§7.6, §7.16 #136). The parameter's value **names a program** by its number, so a
   * search for that program number (`O2000`) finds the call too:
   *   - `'plain'`: the value is the program number (`G65 P2000`, `G66 P2000`);
   *   - `'packed'`: as `'plain'`, and a value of more than four digits may also be read as a
   *     repeat count in front of a four-digit program number (`M98 P52000` = five times
   *     `O2000`; a five- to eight-digit program number is called with `L` instead), so it
   *     names both programs and search finds it under both.
   * Absent: the value names no program. Only search reads it; a replace never follows it.
   */
  programNumber?: 'plain' | 'packed';
  /**
   * B1 (plan "Two-block schema", owner default). On an entry with `blocks: 2` only: the block of
   * the cycle this parameter belongs to (`G71 U… R…` is block 1, `G71 P… Q… U… W… F…` block 2).
   * Absent: it belongs to both blocks with the same meaning. An address may be declared once per
   * block, each time with its own label (`U` of `G71`: the depth of cut in the first block, the
   * finishing allowance in the second); the members that change how a value is read or moved
   * (`unit`, `position`, `axis`, `programNumber`) have to agree between the two, so every reader
   * that asks only "what is `U` of `G71`" stays right in both blocks (`core/codes/load.ts`
   * refuses a second declaration that disagrees). P4h (plan §6.10 rule 11; T118): `unit` alone
   * may differ between a `block: 1` and a `block: 2` declaration; a reader that knows the block
   * (`numberClassOf`'s `cycleBlock`) reads that block's unit, one that does not reads no class.
   *
   * Which block a written block is (`cycleBlockOf`, `core/codes/blocks.ts`; Rust
   * `cycle_block_of` in the crate's `modal.rs`): the second when it writes an address declared for the second
   * block only (`P`/`Q` of `G71`, an axis word of `G74`, `X`/`Z` of `G76`, as the manuals
   * decide it), else the first when it writes an address declared for the first block; else
   * unknown, and the inspector falls back to its pairing of neighbouring blocks.
   */
  block?: 1 | 2;
  /**
   * P4a fix B1 (NC-2; plan §7 #311). The parameter is an **angle** (`'angle'`) or a **side or
   * corner** (`'side'`) in the working plane that places or turns what the cycle cuts: the angle
   * the whole pocket, slot or stud is turned by (Klartext `Q224`, `Q374`), the corner the tool
   * stands at when it is called (`Q367`), the side it approaches from (`Q437`, `Q376`). A
   * rotation or a mirror of the path would have to change it, which gEdit does not do yet, so
   * rotate and mirror refuse the cycle and its calls (`cycle-angle`); translate and address
   * arithmetic read the parameter by its `position` as before (`'none'`). Absent: the parameter
   * is no angle or side of the plane.
   */
  inPlane?: 'angle' | 'side';
  /**
   * What the count word of an arc code does (`sets.path: 'arc'`): `'repeat'` when the whole
   * block is run that many times (Haas `L`), `'turns'` when it is the number of turns to the end
   * point (Mazak `P`). The commands read the arc by it; without it an arc with such a word is
   * not resolved. Absent: the parameter counts nothing on an arc.
   */
  arcCount?: 'repeat' | 'turns';
  /**
   * P4a fix B1 (NC-11; plan §7 #315). On a code with `positionsRotary`: written as `0`, this
   * parameter keeps the rotary axes where they stand (Sinumerik `CYCLE800` `_DIR` 0: compute the
   * frame without moving). Any other value, or the parameter left out, turns them.
   */
  keepsRotary?: boolean;
  /**
   * The number, written as text, at which this parameter selects the **coordinate system of the
   * machine** (`"0"`: Okuma `G15 H0`, `G16 H0`). On a modal code it is in force from this block
   * until the code is written with another number; on any other code for its block alone, and
   * another number then names another work coordinate system for that block. The commands leave
   * positions of the machine as written. A word that is not a plain number is read as a work
   * coordinate system. Read by the Rust crate (`machine_system` in `modal.rs`); nothing in the
   * webview reads it.
   */
  machineValue?: string;
  /**
   * v1.2.0 manual-check fix round (D6-6). On a code with `positionsRotary`: the code turns the
   * rotary axes only in a block that writes this parameter (Klartext cycle 19: the feed `F` or
   * the set-up clearance `ABST` of its 19.1 make the machine position them itself). Read by the
   * built-in commands (`turns_rotary` in the Rust crate's `path.rs`).
   */
  turnsRotary?: boolean;
  /**
   * v1.2.0 manual-check fix round (D6-5; the call twin of `frameZeroWords`). On a call code that
   * opens a frame: the call reads as no frame, and closes the frames of its group instead, when
   * every argument with this mark is written at its value — `'zero'` a plain 0, `'onesDigit'` a
   * whole number whose ones digit is 0 (Sinumerik `CYCLE800` `_ST`). A variable, an empty
   * argument or anything else keeps the frame open.
   */
  frameZero?: 'zero' | 'onesDigit';
  /**
   * D6-5. On a call code that opens a frame: this argument, written as exactly this text, closes
   * the frames of the code's group whatever else the call writes (`CYCLE800` `_TC` `"0"`).
   *
   * 5h-29. Also a word written with `=` behind a code that is no call (Okuma `G171 AHP=4`): it
   * closes when it is the only word of the entry in the block and nothing is calculated there.
   * Another value, a variable, a second word of the entry or none keeps the frame open.
   * Where the group has a modal code that closes it, that code is in force from there on with
   * what it sets (Okuma `G136`: X is a diameter again).
   */
  frameCloses?: string;
  /**
   * P4a fix B1 (NC-8; plan §7 #316). The sign of this value is a **direction**: the direction of
   * the move that follows along the other axis of the plane (Okuma `G75`/`G76` `L`, the chamfer
   * and the corner round at the end of a `G01` move). A mirror would have to change it in some
   * blocks and not in others, which gEdit does not do yet, so the lathe Z mirror refuses a block
   * that writes it (`chamfer-sign`). Only `'next-move'`.
   */
  signOf?: 'next-move';
  /**
   * v1.2 NC fix round (T009, T012). The parameter is a **length that lies along an axis** — a
   * size, a diameter, a radius or a taper, never a position — so a multiply or divide of that
   * axis would have to scale it together with the positions:
   *   - an axis letter (`'X'`, `'Z'`): along that axis whatever the plane (the taper `R` of the
   *     lathe's single passes: a radius difference along X for `G90`/`G92`, a difference along
   *     Z for `G94`);
   *   - `'plane'`: in the working plane in force, along either of its axes (the side lengths,
   *     diameters, corner radii and stock sizes of the Klartext pocket, slot and stud cycles).
   * Address arithmetic never changes such a value: a shift leaves it and lists it as a value of
   * its code, and a multiply or divide of its axis refuses the block, and the cycle or the series
   * of passes it belongs to (`not-scaled`), while the value is in force and not zero. Only with
   * `position` absent or `'none'`. Absent: the parameter lies along no axis.
   */
  lengthAlong?: string;
  /**
   * v1.2 NC fix round. Only with `lengthAlong`: the value stays in force for the blocks after it
   * until it is written as 0 (Sinumerik `RNDM=2` rounds every following corner up to `RNDM=0`).
   * Address arithmetic then refuses every block that moves while it is in force, not only the
   * block that writes it. Absent: the length counts in its own block only.
   */
  lengthInForce?: boolean;
  /**
   * v1.2 NC fix round (T013). On a parameter of a code with `shift` (Fanuc `G10`, its `L`): the
   * values, as plain numbers, with which the block writes a **tool offset** (`G10 L1`, `L10`–`L13`:
   * a length or radius offset, its geometry or its wear) instead of a work offset (`L2`, `L20`).
   * Such a block sets no coordinate system, so the geometry transforms do not refuse it as a
   * coordinate shift. Any other value, a variable, or the parameter left out keeps the reading
   * of `shift`.
   */
  toolOffsetValues?: string[];
  /**
   * v1.2.0 NC fix round (NCR-9b). The address of this cycle's other parameter that gives the
   * **same depth the other way**: one is an absolute position on the tool axis
   * (`position: 'tool-axis'`), its twin the same depth measured from the reference plane
   * (`position: 'none'`) — Sinumerik `DP` ↔ `DPR` and `FDEP` ↔ `FDPR` (CYCLE81 to CYCLE89,
   * CYCLE840, SLOT1/SLOT2 with `_DP` ↔ `_DPR`). The control takes the depth from either; when
   * both are written, the relative one counts (the cycles manual), and an empty or left-out one
   * reads as 0. So an empty parameter of such a pair is **covered** when its twin is written: it
   * is no level the run would have to move. Both sides name each other, and the pair is always
   * one `'tool-axis'` and one `'none'` parameter (`core/codes/load.ts` drops a pair that is not).
   * The Rust crate reads the same member from the loaded entry (`address_arithmetic.rs`,
   * `path.rs`: `param.get("twin")`). Absent: the
   * parameter has no twin, and an empty one reads as 0 on its own.
   */
  twin?: string;
  /**
   * Phase 4 (P4b prelude; Phase 4 plan §6.3, AD-45). What this parameter is to the expansion
   * of a drilling cycle into plain moves (`expand_cycles.rs` in the Rust crate) and to the time estimate
   * (`time_estimate.rs`). Only on an entry with `expand` (`core/codes/load.ts` drops it
   * otherwise), except `'repeat'`: it says how often a cycle runs its block, and so where the
   * tool stands after it under incremental positions, also for a cycle that is not expanded
   * (a tapping cycle; `CodeEntry::repeat` in the Rust crate, read by `path.rs`). A parameter of such an entry **without** a role is not understood: a cycle
   * block that writes it is refused, never expanded with the value ignored. The meaning of
   * each role is the table of §6.3; `'default'` is understood only at the value
   * `CodeExpand.defaults` gives it. Read by `expand_role_of` (the Rust crate's `cycles.rs`); nothing in the webview
   * reads it.
   */
  expandRole?: ExpandRole;
}

/**
 * Phase 4 (P4b prelude; plan §6.3, AD-45). The roles a cycle parameter can have in an
 * expansion; the list and its order are `EXPAND_ROLES` in `core/codes/load.ts` and
 * `EXPAND_ROLES` in the Rust crate's `cycles.rs`.
 *
 * Levels are positions on the tool axis (Z under `G17`). The in-feed goes toward the
 * material (−Z); "above" is away from it.
 */
export type ExpandRole =
  /** A hole position in the working plane, written in the cycle block (Fanuc `X`, `Y`). */
  | 'position'
  /** Absolute level where the feed starts; under incremental distance mode the signed distance from the start level (Fanuc `R`). */
  | 'r-plane'
  /** Absolute level of the workpiece surface or reference plane (Klartext `Q203`, Sinumerik `RFP`). */
  | 'surface'
  /** Unsigned distance above `surface` where the feed starts and a full retract returns to (Klartext `Q200`, Sinumerik `SDIS`). */
  | 'clearance'
  /** Absolute level of the bottom; under incremental distance mode the signed distance from the r-plane (Fanuc `Z`, Sinumerik `DP`). */
  | 'depth'
  /** T108: the bottom measured from `surface`, read as `ExpandSchema.relativeDepth` says (Klartext `Q201` signed, Sinumerik `DPR` unsigned). */
  | 'depth-relative'
  /** Absolute level the tool goes to after the hole (Sinumerik `RTP`). */
  | 'return'
  /** The level after the hole as an unsigned distance above `surface` (Klartext `Q204`). */
  | 'return-relative'
  /** The length of each peck (Fanuc `Q`, Klartext `Q202`). */
  | 'peck'
  /** Absolute level where the first peck ends (Sinumerik `FDEP`). */
  | 'first-peck'
  /** Where the first peck ends, measured from `surface` like `depth-relative` (Sinumerik `FDPR`). */
  | 'first-peck-relative'
  /** How much shorter each further peck is (Klartext `Q212`, Sinumerik `_DAM`). */
  | 'peck-decrement'
  /** The shortest peck (Klartext `Q205`, Sinumerik `_MDEP`). */
  | 'peck-minimum'
  /** The chip breaks before a full retract (Klartext `Q213`). */
  | 'chip-breaks'
  /** The retract of a chip break (Klartext `Q256`, Sinumerik `_VRT`). */
  | 'chip-retract'
  /** After a full retract, the distance above the last bottom down to which the tool comes back at rapid (Sinumerik `_DIS1`). */
  | 'advance'
  /** The dwell at the bottom (Fanuc `P`, Klartext `Q211`, Sinumerik `DTB`). */
  | 'dwell'
  /** The dwell at the top: after each full retract, or at the start (Klartext `Q210`, Sinumerik `DTS`). */
  | 'dwell-top'
  /** The in-feed (Fanuc `F`, Klartext `Q206`, Sinumerik `FFR`). Absent from the entry: the feed in force. */
  | 'feed'
  /** The feed on the way out (Klartext `Q208`, Sinumerik `RFF`). */
  | 'feed-out'
  /** The repeat count (Fanuc `K`). */
  | 'repeat'
  /** Its value picks one case of a `CodeExpandCases` (Sinumerik `VARI`). */
  | 'variant'
  /** The spindle direction the cycle leaves running (Sinumerik `SDIR`). */
  | 'spindle-direction'
  /** The angle of an oriented spindle stop (Sinumerik `POSS`). */
  | 'orient-angle'
  /** The lift-off from the wall: along the first and the second axis of the plane, and along the tool axis (Sinumerik `RPA`, `RPO`, `RPAP`). */
  | 'lift-off-first'
  | 'lift-off-second'
  | 'lift-off-axis'
  /** Understood only at the value (or one of the values) `ExpandSchema.defaults` gives it (or empty, or left out); any other value refuses the block. */
  | 'default';

/** P4b (plan §6.3). A level a step moves to; how each is computed is §6.3, "Levels". */
export type ExpandLevel = 'start' | 'r-plane' | 'clearance' | 'depth' | 'return';

/**
 * P4b (plan §6.3). Where a value of a step comes from: a parameter of the cycle by its role,
 * or a field of the run's form (the two machine-dependent peck values of Q4-9, prefilled
 * from `MachineConfig.params.motion`).
 */
export type ExpandValue = { role: ExpandRole } | { form: 'peckRetract' | 'peckClearance' };

/** P4b (plan §6.3, "Steps"). One step of one hole, in the order the control runs it. */
export type ExpandStep =
  /** At rapid along the tool axis to a level. A `return` that is not above the tool writes nothing. */
  | { step: 'rapid'; to: ExpandLevel }
  /** At a feed along the tool axis to a level; `feed` names the role (default `'feed'`). */
  | { step: 'feed'; to: ExpandLevel; feed?: 'feed' | 'feed-out' }
  /**
   * The in-feed from where the tool stands to `depth` in pecks. `chip-break`: after each peck
   * but the last, back by `retract`; `full-retract`: back to `back`, then at rapid down to
   * `reentry` above the last bottom; `universal`: `chip-breaks` chip breaks, then a full
   * retract. `retractAt`: how a retract moves (default rapid).
   */
  | {
      step: 'pecks';
      mode: 'chip-break' | 'full-retract' | 'universal';
      retract?: ExpandValue;
      back?: ExpandLevel;
      reentry?: ExpandValue;
      retractAt?: 'rapid' | 'feed-out';
    }
  /** A dwell for the `dwell` (bottom) or `dwell-top` (top) value; nothing when it is absent or 0. */
  | { step: 'dwell'; at: 'bottom' | 'top' }
  /** The entry of the database with `sets.spindle: 'off'` in the spindle's group. */
  | { step: 'spindle-stop' }
  /** The spindle code in force before the cycle, or the one `spindle-direction` names. */
  | { step: 'spindle-restore' }
  /** An oriented spindle stop at `orient-angle`. */
  | { step: 'orient' }
  /** At rapid by the lift-off values (`back`: the same move the other way). */
  | { step: 'lift-off'; back?: boolean };

/** P4b (plan §6.3). How one drilling cycle runs, in steps the expansion knows. */
export interface ExpandSchema {
  /** What the message and the statistics call the cycle. */
  kind: 'drill' | 'peck' | 'bore';
  /** One hole, from the position above it to the return level; the position move itself is §6.3 rule 4. */
  steps: ExpandStep[];
  /** Where `return` is: by the cycle-return code in force (`CodeSets.cycleReturn`) or by the `return`/`return-relative` role. */
  returnBy: 'code' | 'role';
  /** How a `depth-relative` or `first-peck-relative` value is read: `'signed'` surface + value; `'into-material'` surface − value, the value without a sign. */
  relativeDepth?: 'signed' | 'into-material';
  /** What the blocks after the cycle find in force: `'before'`, what was in force before the cycle (written back, §6.3 rule 7); `'cycle'`, what the expansion left. */
  leaves: { motion: 'before' | 'cycle'; feed: 'before' | 'cycle' };
  /**
   * The `'default'` parameters by address: the value besides empty and absent that the expansion
   * understands, or a list of values the manuals prove equivalent (Sinumerik `_AXN`: 0 and 3 both
   * name the third axis of the plane); compared as numbers.
   */
  defaults?: Record<string, string | string[]>;
  /**
   * What a `feed-out` value of 0 means, where the manual gives it a meaning (the owner,
   * 2026-10-20; Klartext 201: `Q208=0` retracts at the plunging feed `Q206`): `'feed'`, the
   * moves at `feed-out` run at the `feed` value. Without it, as for every other feed, a value of
   * 0 or less refuses the block (`value-missing`). Needs the roles `feed` and `feed-out`.
   */
  feedOutZero?: 'feed';
}

/** P4b (plan §6.3). A cycle whose way of running one parameter picks (Sinumerik `CYCLE83` `VARI`). */
export interface CodeExpandCases {
  /** The address of the parameter with `expandRole: 'variant'`. */
  by: string;
  /** Its value as written (`"0"`, `"1"`) → the schema; any other value refuses the block. */
  cases: Record<string, ExpandSchema>;
}

/** P4b (plan §6.3, AD-45). `CodeEntry.expand`. */
export type CodeExpand = ExpandSchema | CodeExpandCases;

/**
 * P4b (plan §6.3). How the expansion writes a dwell with this code, and how the statistics
 * read one: the address that takes seconds, the one that takes the machine's least time
 * increments (Fanuc `P`), the one that takes spindle revolutions (Sinumerik `S`), or, where a
 * dwell is more than one word, the lines it is written as with `{s}` for the seconds (Klartext
 * cycle 9). The addresses are parameters of the entry. A list names every letter the control
 * reads the time under (Brother `G4` P and X); a dwell is written with the first. Read by the
 * Rust crate (`dwell_addresses` in `cycles.rs`).
 */
export interface DwellForm {
  seconds?: string | string[];
  increments?: string | string[];
  revolutions?: string | string[];
  /** The words count spindle revolutions while the feed per revolution is in force (Mazak series T). */
  turnsUnderFeedPerRev?: boolean;
  lines?: string[];
}

/**
 * P6, AD-19. What a code switches on. This is the whole of "what does this code mean to
 * the modal state": the interpreter reads these members and nothing else, so a dialect is
 * described here and never in code.
 */
export interface CodeSets {
  /** `'travel-time'` (M9 review F8): Sinumerik `G931`, whose F is the time the move takes. */
  feedUnit?: 'per-minute' | 'per-rev' | 'per-tooth' | 'inverse-time' | 'travel-time';
  /**
   * On an entry for a word written with `=` (Sinumerik `SVC=`), which is a value and never
   * a code (§7.5) and so switches nothing, `'surface'` says what the word's own value is:
   * a cutting speed, which scale_speed treats like the `S` of constant surface speed
   * (2026-09).
   */
  speedUnit?: 'rpm' | 'surface';
  distance?: 'absolute' | 'incremental';
  units?: 'mm' | 'inch';
  /**
   * Beside `units`: the code switches the units of the positions alone, and `F` stays in the units
   * the machine is set up for (Sinumerik `G70`, `G71`; `G700` and `G710` switch both).
   */
  unitsFor?: 'positions';
  plane?: 'XY' | 'ZX' | 'YZ';
  /**
   * The entry starts or cancels a cycle. A `'start'` on a **non-modal** entry (the Fanuc
   * lathe `G70`–`G76`) applies to its own block only.
   *
   * P9 (§7.4, AD-19, the "defined cycle"): three more values describe a control whose
   * cycles are **defined** once and **called** later (Klartext), next to the Fanuc model of
   * `'start'`/`'cancel'`:
   *   - `'define'`: the block stores this cycle as the defined one, replacing any earlier
   *     definition; it does not run it (`CYCL DEF 200`). Only the next `'define'` replaces
   *     it: no call and no tool change ends a definition.
   *   - `'call'`: the block runs the defined cycle once (`CYCL CALL`, `M99`), and ends a
   *     modal call that is in force.
   *   - `'call-modal'`: from this block on, the defined cycle runs after every positioning
   *     block, until a `'call'` or the next `'define'` (`M89`).
   *
   * Phase 3 adds one value for a control that makes a cycle modal by a word written **in
   * front of** the cycle (Sinumerik `MCALL CYCLE81(…)`):
   *   - `'call-modal-next'`: the cycle started in the same block (a `'start'` entry, written
   *     as a call or a code) does **not** run in this block; it becomes the active cycle and
   *     runs after every following positioning block, a rapid one included, until the word
   *     stands alone (`MCALL`, which ends it) or a block writes it with another cycle (which
   *     replaces it). Nothing else ends it: neither a motion code nor a cycle cancel.
   * A cycle that takes effect where it is defined (a datum shift, a working-plane tilt)
   * carries none of the three: it is never called and never replaces the defined cycle.
   * The interpreter reads these values and no dialect name; WP9.5 implements them in
   * the Rust crate's `modal.rs`, the TypeScript interpreter follows the
   * same goldens in Phase 3.
   */
  cycle?: 'start' | 'cancel' | 'define' | 'call' | 'call-modal' | 'call-modal-next';
  /**
   * The `S` word of this block is a spindle-speed **limit**, not a speed (Fanuc A `G50`,
   * B `G92`; Sinumerik `G26`, and `G25` with `speedLimitBound: 'lower'`). Anything that
   * scales speeds never scales it as a speed; which side it bounds says `speedLimitBound`.
   */
  speedLimit?: boolean;
  /**
   * P9 (TODO "Ahead"; §7.2, §7.16). Which side of the speed range the `speedLimit` of this
   * block bounds. Absent: `'upper'`, the clamp every entry meant before M9, so no reading
   * changes. `'lower'` (Sinumerik `G25`) is a minimum: its value is not a clamp, the modal
   * state's `speedLimit` (the clamp in force) does not take it, and a script that offers
   * to scale clamps leaves it alone. Only valid together with `speedLimit: true`
   * (`core/codes/load.ts` drops it otherwise). Set on Sinumerik `G25`.
   */
  speedLimitBound?: 'upper' | 'lower';
  /** Switches diameter programming (Sinumerik `DIAMON` on, `DIAMOF` off, `DIAM90` absolute-only). */
  diameter?: 'on' | 'off' | 'absolute-only';
  /**
   * P10 (owner/orchestrator decision of 2026-10-04; plan §7.2, §7.16 #107). Switches
   * **tool centre point control** on or off: while it is on, the `X`/`Y`/`Z` of a block are
   * the tool tip in the workpiece, whatever the rotary axes do (Fanuc `G43.4`/`G43.5` on,
   * `G49` off; Klartext `M128` and `FUNCTION TCPM` on, `M129` and `FUNCTION RESET TCPM`
   * off; Sinumerik `TRAORI` on, `TRAFOOF` off). It is **no frame** (`CodeEntry.frame`): a
   * block under it can be judged. The modal state's `tcp` follows it (§7.4); another code of
   * the same modal group as the code that switched it on (`G43` after `G43.4`) ends it too.
   */
  tcp?: 'on' | 'off';
  /**
   * P10 (§7.2, §7.4, §7.16 #108). A bare axis letter in this block (an axis word without a
   * value: `TOOL CALL 1 Z S3000`) names the **tool axis**, and with it the working plane:
   * `Z` → `XY`, `Y` → `ZX`, `X` → `YZ`; another letter makes the plane unknown. Set on the
   * Klartext tool call, which is where that control takes its plane from. Only `true`.
   */
  planeFromAxisWord?: boolean;
  /**
   * M10 (WP10.2, the program checks; plan §7.16). The code starts (`'on'`) or stops
   * (`'off'`) the spindle the program's plain speed word drives (`M3`, `M4` / `M5`; Klartext
   * `M13`, `M14`). A spindle addressed by its number (`M2=3`) is the script's reading of the
   * assignment, never a code.
   */
  spindle?: 'on' | 'off';
  /** M10 (WP10.2). The same for a driven tool's own spindle (Okuma `M13`, `M14` / `M12`). */
  toolSpindle?: 'on' | 'off';
  /**
   * M10 (WP10.2). The code moves at rapid (`'rapid'`: `G0`) or at the feed (`'feed'`: the
   * path and thread moves, the Klartext path functions). A block cuts only under `'feed'`.
   */
  motion?: 'rapid' | 'feed';
  /**
   * Phase 3 (P3a prelude; Phase 3 plan §6.6, P3.7). The path of a `motion: 'feed'` code is
   * an arc (`G2`, `G3`, Sinumerik `CIP` and `CT`, the Klartext circles `C`, `CR`, `CT`, `CP`,
   * `CTP` and the circular approach and departure). Absent: a straight line. `'cycle'`: each
   * block of the code is a whole pass of its own (approach, cut, retract, return; the lathe
   * single passes, Fanuc system A `G90`, `G92`, `G94` and system B `G77`, `G78`, `G79`),
   * which the colours show as a cycle. Also read by the path tracker of the scripts (v1.2.0,
   * T111: such a block reaches the point it writes and leaves the tool at its start, and the
   * extents add the start of a taper) and by the lathe Z mirror (a block of it that writes a
   * taper `R` is refused as `single-pass-taper` unless it is refused as a thread).
   */
  path?: 'arc' | 'cycle';
  /**
   * Phase 4 (P4a prelude; Phase 4 plan §6.2, AD-42). The direction of the arc this code
   * cuts, **as the control defines it**: `'cw'` clockwise (`G2`), `'ccw'` counter-clockwise
   * (`G3`), seen from the positive end of the axis normal to the plane toward its negative
   * end (G17: from +Z, G18: from +Y, G19: from +X) in the right-handed system. On a lathe the
   * arc looks the other way round when the turret is behind the centre line, but the code
   * means the same, and that is what is recorded. Only on an entry with `path: 'arc'`
   * (`core/codes/load.ts` drops it otherwise). A mirror swaps the code for the one of the same
   * group with the other value, so an arc code without it (`CIP`, `CT`, Okuma `G102`) cannot be
   * mirrored. Read by the Rust crate's `path.rs`/`geom.rs` (`arc_direction_of` in `modal.rs`) and `arcDirectionOf`.
   */
  arcDirection?: 'cw' | 'ccw';
  /** M10 (WP10.2). Cutter or nose radius compensation on (`G41`, `G42`, `RL`, `RR`) or off (`G40`, `R0`). */
  radiusComp?: 'on' | 'off';
  /**
   * Phase 4 (P4a prelude; plan §6.2, AD-42). The side of the path the tool keeps to under
   * this compensation code, seen along the direction of travel: `'left'` (`G41`, `RL`) or
   * `'right'` (`G42`, `RR`). Only on an entry with `radiusComp: 'on'` (dropped otherwise). A
   * mirror swaps the code for the one of the same group with the other value; a compensation
   * code without it (five-axis `G41.2`–`G42.6`, the leading-edge `G41.3`) cannot be mirrored.
   */
  compSide?: 'left' | 'right';
  /** M10 (WP10.2). A tool length offset on (`G43`, `G44`, `G43.4`, `G43.5`) or off (`G49`). */
  lengthComp?: 'on' | 'off';
  /** M10 (WP10.2). Leaving this modal code sets the spindle speed to zero (Sinumerik `G331`, `G332`). */
  exitSpeed?: 'zero';
  /** M10 (WP10.2). From this code on the control reads its ISO dialect (`'iso'`, Sinumerik `G291`) or its own language (`'native'`, `G290`). */
  language?: 'iso' | 'native';
  /**
   * Phase 4 (P4b prelude; plan §6.3). The level a drilling cycle returns to after each hole
   * while this code is in force: `'initial'` the level the tool stood at when the cycle
   * started (Fanuc `G98`), `'r-plane'` the level where the feed starts (Fanuc `G99`). Read by
   * the expansion and the statistics for a schema with `returnBy: 'code'`; nothing in the app
   * reads it. `'level'`: the level the last `returnLevel` code wrote (Okuma `M53` with `G71`);
   * `'limit'`: the travel limit of the machine (Okuma `M52`, for its block). The expansion and
   * the statistics do not work out these two; the transforms and Address Arithmetic read them.
   */
  cycleReturn?: 'initial' | 'r-plane' | 'level' | 'limit';
  /**
   * `'on'`: from the next block on, the control runs a program after every move (Okuma `MODIN`),
   * until a code with `'off'` (`MODOUT`, `G224`). The calls nest: `'off'` ends the last one that
   * a code of the same `group` began, and none when there is no such code. The commands do not change the positions in
   * between: the called program is not known. Sinumerik `MCALL` with a program behind it needs
   * no mark, and Fanuc `G66` has its own (`wordsAreData` on a modal code). Read by the Rust
   * crate (`modal.rs`); nothing in the webview reads it.
   */
  callAfterMoves?: 'on' | 'off';
  /**
   * The axes the code takes to their zero point without a word for them (Brother `M410`, which
   * turns the pallets, takes Z up first: `['Z']`), as single capital letters. Where that point is
   * in the program's coordinates is not known, so the position of such an axis is unknown until
   * the program writes it again. Read by the Rust crate (`homed` in `path.rs`); nothing in the
   * webview reads it.
   */
  home?: string[];
  /**
   * What the plain spindle word (`S`) is from this code on: `'angle'` a position of the spindle
   * and no speed (Okuma machining centre `G297`), `'speed'` a speed again (`G296`). Scale Spindle
   * Speed leaves the angles as written. Read by the Rust crate (`scale_speed.rs`); nothing in the
   * webview reads it.
   */
  spindleWord?: 'angle' | 'speed';
}

/** One G/M code, address keyword or cycle. */
/** Phase 5 (5d-20). One row of `CodeEntry.wordConflicts`. */
export interface WordConflict {
  /** The addresses it is about, upper case; one of them in the block is enough. */
  words: string[];
  /** Only with one of these whole numbers behind the word (`G10 L2`). Absent: with any value. */
  values?: string[];
  /** The states, as in `CodeEntry.conflicts`. */
  conflicts: string[];
  /**
   * Only when the block writes the work offset in use. `word` names it: with `codes` its number
   * counts them from 1 (`P2` is `G55`); without, it is the number written with the offset code
   * (`G54.1 P2`).
   */
  offsetInUse?: { word: string; codes?: string[] };
}

export interface CodeEntry {
  /** Canonical form, without zero padding: `G1`, `M8`, `G54.1`, `CYCL DEF 200`, `L`. */
  code: string;
  /**
   * Phase 3 (P3b prelude; Phase 3 plan §7 #227; the first half of the NC-14 flag). `2`: the cycle
   * is written in two blocks with the same code (the lathe roughing and threading cycles in their
   * two-block form, `G71 U… R…` then `G71 P… Q… U… W… F…`). The cycle form (P3.8) refuses such a
   * cycle: it writes one block. B1: `CodeParam.block` says which parameter belongs to which
   * block, the inspector and the hover read it (`core/codes/blocks.ts`), and the pairing of
   * neighbouring blocks is only the fallback for an entry without it. Set by P3.6 from the
   * manuals.
   */
  blocks?: 2;
  /** Other spellings that mean the same, e.g. `['G01']`. */
  aliases?: string[];
  /** Free text, but the known groups drive sorting and the modal state: `motion`, `plane`,
   * `distance`, `feedmode`, `offset`, `compensation`, `cycle`, `spindle`, `coolant`, `program`. */
  group?: string;
  /** Stays active until another code of the same group replaces it. */
  modal?: boolean;
  /** Feed is tied to the thread pitch here, so feed scaling has to skip the block. */
  pitchFeed?: boolean;
  /**
   * The same number means a threading cycle on another kind of machine, or in another
   * G-code system of this dialect, so whether `F` is a feed rate or a thread lead cannot
   * be decided from the code alone.
   *
   * Fanuc `G76` is a fine boring cycle on a mill and a multi-pass threading cycle on a
   * lathe in G-code system A; `G92` sets the coordinate system on a mill and is the
   * single-pass threading cycle on that same lathe. Until a lathe profile ships, a lathe
   * program is opened with the mill profile, and `scale_feed` multiplied thread leads
   * (G8 M4). Anything that scales a feed treats this like [`pitchFeed`] — it refuses —
   * but says that it refused because the meaning is ambiguous, not because it knows the
   * value is a pitch. Refusing a real fine-boring feed costs one manual edit; scaling a
   * thread lead scraps the part.
   *
   * M6 (G8) carries the same flag the other way and across the two G-code systems of the
   * lathe: the lathe's `G74` is a face pecking cycle whose `F` is an ordinary feed and a
   * left-hand tapping cycle on a mill; `G78` is a threading pass in G-code system B and
   * nothing at all in system A; and system B's `G92` is the coordinate set while system
   * A's is the threading pass. Whichever way round a program and a profile are paired,
   * the number is refused and the line is reported.
   */
  pitchFeedAmbiguous?: boolean;
  /**
   * 2026-09 (review finding NC1). Set together with [`pitchFeedAmbiguous`]: the reading of
   * the number on the other kind of machine is a **tap**, not a thread (Okuma `G84`, a LAP
   * code on the lathe and the tapping cycle of the machining centres, whose programs open
   * with the Okuma profile; Okuma `G88`; the lathe's `G74`, the left-hand tap of a mill).
   * A tap's speed and feed are tied by the pitch, and the feed of such a block is refused
   * already, so anything that scales speeds leaves the speed of the block, and the speed in
   * force when it runs, as written too (owner decision 1 of 2026-09-27). A code whose other
   * reading is a thread (`G76`, `G92`) keeps its speed scaled with a warning, as a thread
   * does.
   */
  tappingElsewhere?: boolean;
  label: string;
  description?: string;
  params?: CodeParam[];
  /** Not confirmed against the syntax notes yet: never shown in hover (WP3.6). */
  verify?: boolean;
  /**
   * B1 (owner decision of 2026-10-10: code data filled from the manuals is marked for the owner's
   * later review, like the templates' `review`). `'pending'`: written or changed from the control
   * manuals and not reviewed by the owner yet; removed entry by entry by that review. Unlike
   * `verify` it changes nothing the app shows or computes: the entry is used as written. Read by
   * the loader only (any other value is reported and dropped); it is text, not meaning, so a
   * user file that writes it is not listed as a change of meaning.
   */
  review?: 'pending';
  /** P6. What this code switches on, for the modal interpreter (AD-19). */
  sets?: CodeSets;
  /**
   * P8. The `F` word of a block with this code is a **time**, not a feed: the dwell of
   * Okuma `G04` is `F` seconds, and so is Sinumerik `G4 F`.
   *
   * Everything that reads or changes feeds has to skip such a block. Scaling the dwell of
   * a chip-breaking peck by the feed factor would change how long the tool stands still at
   * the bottom of the hole, and reporting it as a feed would put a time into the feed
   * range of the program report.
   */
  fNotFeed?: boolean;
  /**
   * 2026-09 (owner decision of 2026-09-27). The code taps a thread: a tapping cycle, a
   * rigid-tapping call or a tapping mode (Fanuc `G84`, `M29`, `G63`; Sinumerik `G331`,
   * `CYCLE84`; Klartext cycle 207). The spindle speed and the feed of a tap are tied by
   * the pitch, so the speed of such a block, and the speed in force when it runs, is left
   * as written by anything that scales speeds. Threading (`G32`, `G76`) is not tapping.
   *
   * Independent of [`pitchFeed`]: a rigid-tapping cycle whose lead is one of its own
   * arguments (`CYCLE84`) taps without taking its lead from the feed word.
   */
  tapping?: boolean;
  /**
   * 2026-09. The address words of a block with this code are its arguments or its data,
   * not the program's feed and speed: the arguments of a macro call (`G65 P9810 F3000.`)
   * and the values of a data-setting block (`G10`). Anything that scales feeds or speeds
   * leaves them as written and says so.
   *
   * P9 (roadmap R3, §7.16): **every** word of such a block is data, its axis words
   * included, so `wordsAreData: true` also means `axisWords: 'data'` — read both through
   * `axisWordsOf` (`lookup.ts`) / `axis_words_of` (the Rust crate's `modal.rs`), never one of them alone.
   */
  wordsAreData?: boolean;
  /**
   * Only on a modal code with `wordsAreData`: the words of the blocks behind the code are its
   * arguments too, until a code of its group ends it (Fanuc `G66.1` … `G67`; the control reads
   * every block in between as if `G65` stood in front of it). The commands of the Rust crate then
   * read such a block as they read the block of the code itself, and `S`, `F`, `T` and the M codes
   * in it change nothing in the modal state. Read by both modal interpreters and by the program map.
   */
  argumentsBehind?: boolean;
  /**
   * P9 (roadmap R3, §7.2, §7.16). What the **axis** words of a block with this code are,
   * where they are not a move to a position in the program's own frame. The block's
   * feed and speed words keep their meaning (that is the difference to `wordsAreData`):
   *   - `'data'`: values, not a position — a coordinate set or a local shift (`G92 X…`,
   *     `G52 X…`, lathe A `G50 X… Z…`, whose `S` is still a clamp), the centre and angle of
   *     a rotation (`G68 X… Y… R…`), a frame origin (`G68.2 X…`, `CYCL DEF 7`).
   *   - `'machine'`: a position, but not in the program's frame — machine coordinates or a
   *     reference point (`G53`, Klartext `M91`/`M92`, Sinumerik `G75`, `SUPA`; `G28`, whose
   *     words are the point on the way to the reference point, as WP9.2 settles it).
   * Absent: an ordinary block, its axis words are positions in the program's frame.
   * Extents (WP10.3) leave both kinds out of the ranges, and list `'machine'` blocks;
   * address arithmetic (WP10.4) leaves `'data'` words alone and refuses and lists a
   * `'machine'` block. Neither keeps a list of codes of its own. Set by WP9.1 and WP9.2.
   */
  axisWords?: 'data' | 'machine';
  /**
   * P9 (roadmap R3, §7.2, §7.16). The code opens or closes a coordinate frame that is not
   * the program's own: a tilted working plane, a rotation, a transformation or a shift
   * (`'open'`: Fanuc `G68`, `G68.2`–`G68.4`, `G51.1`, Klartext `PLANE SPATIAL`, cycle 19,
   * Sinumerik `CYCLE800`, `TRANSMIT`, `ROT`; `'close'`: `G69`, `G69.1`, `PLANE RESET`,
   * `TRAFOOF`). Where the same code both opens and closes, depending on its values
   * (`CYCLE800()` with zero angles, `G52 X0 Y0`), it is `'open'`: the safe reading, which
   * refuses where it could have worked.
   *
   * P10 (§7.4 rule 13, §7.16 #109): a `'close'` ends the open frames **of its own
   * `group`** (a close without a group, those without one): `G69` ends `G68`, not the
   * scaling of `G51`; `PLANE RESET` ends a `PLANE` and cycle 19, not the mirror of cycle 8;
   * `TRAFOOF` ends `TRANSMIT`, not `CYCLE800`. Opening a code that is already open does not
   * stack. The modal state's `frame` is the frame in force; tool centre point control is
   * `sets.tcp`, never a frame (`TRAORI` lost its `'open'` at P10).
   * Set by WP9.1 and WP9.2; read by WP10.3 and WP10.4 instead of a list of codes.
   */
  frame?: 'open' | 'close';
  /**
   * A signal can end the move before the position the block writes (a probe move, Fanuc `G31`):
   * where the tool stands after it is not known, so the axes it writes are not known until the
   * program writes them again. The position itself still counts as one the tool can reach
   * (Extents). Read by the path tracker of the Rust crate (`path.rs`); nothing in the webview
   * reads it.
   */
  mayStopShort?: boolean;
  /**
   * What the control does with the spindle by itself (5c-03). `'starts'`, on a cycle: it switches
   * the spindle on while the cycle runs, so the call needs no `M3` before it, and is no spindle
   * start for what follows. On a cycle that runs where it is written (5c-72, Okuma `G181`) it turns
   * the driven tool; behind it nothing is said of a standing tool until its stop code. `'orients'`: it stops the spindle at an angle, on a cycle at its call
   * (291). Read by Check Program
   * only (`program_checks.rs`): no "cut without a spindle" at such a call, and none after an
   * orientation until the next spindle code or tool call.
   */
  ownSpindle?: 'starts' | 'orients';
  /**
   * The cycle works where it is defined and is never called (Heidenhain cycle 14, DIN/ISO `G37`;
   * 5d-45). Read by Check Program only: a cycle call after nothing but such cycles calls no cycle.
   * An entry of another modal group (a datum shift) needs no mark. Only `true`.
   */
  actsAtDefinition?: boolean;
  /**
   * On a code with `axisWords: 'machine'`: the positions of the block count from a point the
   * machine builder sets, not from the machine datum (Heidenhain `M92`). Read by Check Program
   * only: they are not compared with the travel of the machine. Only `true`.
   */
  builderDatum?: boolean;
  /**
   * 5h-34, 5h-37. The code is described here, but not what it does to the coordinates: it holds
   * positions, moves axes to a place the program does not write, sets the datum or turns the
   * coordinate system (a Heidenhain probing cycle), and gEdit does not read that. Every command
   * that moves or measures positions takes the block for one with a code it does not know:
   * Translate, Rotate and Mirror refuse it (`unknown-code`), and a selection behind it gets the
   * warning. Behind it no command knows where the tool stands. The help and Edit Cycle use the
   * entry like any other. Only `true`.
   *
   * Not the profile's `syntax.positionsUnread`: that one is for a whole dialect whose positions are
   * not read yet and goes when they are; this one is for one code, and it stays then.
   *
   * It is a mark of the **code**. Where only a word of a code that is read otherwise is not read
   * (an axis word beside a code that does not explain it), the word is the unknown and the code keeps
   * its reading; that is no case for this mark.
   */
  effectUnread?: boolean;
  /**
   * 5h-30. The code switches several modes at once: both modal interpreters and the path tracker
   * apply the codes named here behind it, in this order, as if they were written in the block
   * (Okuma `G151`: `M110`, `G138`, `G149`). Only codes of the same file; their own `actsAs` is not
   * followed. The frames then carry the names of those codes and the line of this one, each code
   * once, as always. Not to be mixed up with `frameParts`, where several blocks of one code give
   * one frame.
   */
  actsAs?: string[];
  /**
   * On a modal code of the group `motion`, which ends the drilling cycle in force: `'always'`
   * when it does not on this control (Okuma `G60`), `'start-block'` when it does not in the
   * block that starts the cycle, also written behind it (Okuma `G81 X1. … G0`). Absent: it ends
   * the cycle. Read by both modal interpreters (`modal.ts`, the Rust crate's `modal.rs`).
   */
  keepsCycle?: 'always' | 'start-block';
  /**
   * The axis word of the code is the **level drilling cycles return to** while a code with
   * `sets.cycleReturn: 'level'` is in force (Okuma `G71 Z…` with `M53`): a position on the tool
   * axis, absolute in every distance mode, in a block that moves nothing. The transforms and
   * Address Arithmetic change it together with the cycles that use it, or refuse. Read by the
   * Rust crate; nothing in the webview reads it.
   */
  returnLevel?: boolean;
  /**
   * Only with `frame: 'open'`: the code is no rotation, mirror or scaling; gEdit cannot read the
   * positions under it (a hole pattern, a cylindrical path). The commands treat it like every
   * frame and only word their rows differently. Read by the Rust crate; nothing in the webview
   * reads it.
   */
  frameUnread?: boolean;
  /**
   * Only with `frame: 'close'` and a `group`: the frame this code ends may be in force **from the
   * start of the program** without being written, because a parameter of the control decides it
   * (Mazak series T `G52.5`, parameter F114 bit 6). When the code is the first of its group in the
   * program and a position stands above it, the positions above and below it may count from two
   * zero points, so it opens a frame of its own that nothing ends. Before every position, or behind
   * a code of its group, it only closes. Read by both modal interpreters (`modal.ts`, the Rust
   * crate's `modal.rs`).
   */
  frameFromStart?: boolean;
  /**
   * The groups whose open frames this code ends besides its own (Mazak series T: `G13.1` ends the
   * polar input of `G122` too, `G12.1`, `G7.1` and `G69.5` end the radius reading of `G122.1`). Only
   * with `frame`. Read by both modal interpreters.
   */
  frameEndsGroups?: string[];
  /**
   * Only with `wordsAreData`: what the `S`, `F` and `T` of the block are for, because they are not
   * for the tool in use. `'other-side'` is the other turret or headstock (Mazak series T `G112`),
   * `'macro'` the arguments of a macro (`G65`), `'next-program'` a program number (`M998 S2000`).
   * The feed and the speed in force stay as they were, and the tool list names the words and books
   * them to no tool. Read by both modal interpreters and by the tool list of the Rust crate.
   */
  ratesFor?: 'other-side' | 'macro' | 'next-program';
  /**
   * Only with `frame: 'open'` and `axisWords: 'data'`: the code opens its frame **for the axes
   * the block writes** (Fanuc `G51.1 X0. Y0.` mirrors X and Y; a second `G51.1` adds its
   * axes). A closing code of the same `group` ends the frame only for the axes it names
   * (`G50.1 X0.` leaves the mirror in Y); the frame is closed once every opened axis is named,
   * or by a closing block that names no axis. Without the flag a closing code ends the whole
   * frame. Read by both modal interpreters (`modal.ts`, the Rust crate's `modal.rs`).
   */
  frameByAxis?: boolean;
  /**
   * P10 (§7.4 rule 13, §7.16 #109). Written **without values** — an empty argument list
   * (`CYCLE800()`), or a block with no value word besides its codes (`TRANS`, `ROT`,
   * `SCALE`, `MIRROR` alone) — the code closes the open frames of its own `group`, whatever
   * `frame` says. The Siemens manuals state both: `CYCLE800()` clears the swivel frames, and
   * a frame instruction without an axis clears the programmable frame. Only `'close'`.
   * Anything with a value keeps the safe reading of `frame` (`'open'`).
   */
  frameWithoutValues?: 'close';
  /**
   * Owner decision of 2026-10-08 (M10-2; §7.4 rule 13). The angle words of a tilt that reads as
   * **no tilt when every one of them is zero** (Klartext cycle 19's `A`, `B`, `C`; `PLANE
   * SPATIAL`'s `SPA`, `SPB`, `SPC`). A block of this code that writes none of them changes no
   * frame (`CYCL DEF 19.0` names the cycle, its `19.1` gives the angles); one that writes
   * them opens the frame while any of them stands at a value other than zero, and closes the
   * frames of its `group` once all of them are zero. A word the block does not write keeps
   * its earlier value (the TNC manual: an angle that is not programmed stays unchanged), and
   * a value that is not a plain number (`SPB+Q5`) counts as not zero, so a frame stays open
   * when in doubt. A code that stands in a block of its own (`alone`) opens the frame also when
   * its block writes none of the words (`G7.1 H20.`, `G7.1`): no other block gives them, and only
   * a written 0 closes it; not so with `frameWithoutValues: 'close'`. Read by the modal
   * interpreter (`nc/modal.ts` and the Rust crate's `modal.rs`).
   */
  frameZeroWords?: string[];
  /**
   * M12.5 (§7.16 #180; TNC 640 cycle manual, cycle 19: "define
   * cycle 19 again and answer the dialog question with NO ENT" switches the tilt off). The
   * sub-block number — the digits after the point, `"1"` for `CYCL DEF 19.1` — whose block,
   * when it writes **none** of the `frameZeroWords`, closes the frames of the code's `group`.
   * Any other block that writes none of them still changes nothing (`CYCL DEF 19.0` only
   * names the cycle), and a sub-block that writes some of them keeps the `frameZeroWords`
   * reading. Only meaningful with `frameZeroWords`. Read by the modal interpreter
   * (the Rust crate's `modal.rs`); the loader (`load.ts`) copies it (WP-RP4).
   */
  frameEmptyCloses?: string;
  /**
   * M10 (WP10.2, the program checks; plan §7.16). The states in which the control refuses
   * this code, each one of `tcp`, `radiusComp`, `lengthComp`, `cycle` (a modal cycle or call),
   * `surfaceSpeed`, `feedNotPerMinute`, `frame:<group>` (an open frame of that group), or
   * `code:<code>` (that one code in force, manual-check fix D6-3: `G43.4` refuses `G68`); a
   * leading `!` turns one round ("refused unless"): Fanuc `G53.1` is `['!frame:frame']`. Read
   * by `program_checks.py` (`stateConflicts`).
   */
  conflicts?: string[];
  /**
   * Phase 5 (5d-20). The states in which the control refuses single words of this code and not
   * the code itself (Brother: a corner `,C` under scaling, `G10` with `L2` under a mirror). Read
   * by the program checks only (the Rust crate's `code_entry.rs`).
   */
  wordConflicts?: WordConflict[];
  /**
   * D7.6. On the code that switches to the ISO dialect (`sets.language: 'iso'`): the codes that
   * only the ISO dialect has, each group with the words of which its block writes one. Such a block
   * above the first `G290` of a program says that the control came up in ISO mode
   * (`core/profiles/isoSwitch.ts` and `iso_parts` of the crate's `run.rs`). A code that some
   * Siemens program can hold must not be here: its program would be refused.
   */
  isoMarks?: { codes: string[]; words: string[] }[];
  /**
   * M10 (WP10.2). The code has to stand in a block of its own (Fanuc `G53.1`, Okuma `M110`).
   * On a `wordsAreData` code (a macro call, `G65`) its arguments may follow it.
   */
  alone?: boolean;
  /** M10 (WP10.2). The block of this code has to write at least one of these addresses or keywords (Klartext `PLANE …` one of `MOVE`, `TURN`, `STAY`). */
  requires?: string[];
  /**
   * Wave Y (T093). On a DEF-active cycle with parameters (a `cycle` entry with no `sets.cycle`,
   * Klartext cycle 20 CONTOUR DATA): the codes of the cycles that read its values when they are
   * called (`CYCL DEF 21` to `CYCL DEF 24`). Address arithmetic moves such a cycle and the
   * definitions and calls of those cycles together or not at all (`address_arithmetic.used_by`).
   */
  usedBy?: string[];
  /**
   * B1 (A6, owner decision of 2026-10-10). Addresses this code takes as words of its own when they
   * stand **behind** it in its block: the words written there belong to the code, not to the
   * path. Klartext `M128 F800` is the feed of the compensating moves, `PLANE … MOVE … F2000`
   * the feed of the tilting move, cycle 19's `F` the feed of the rotary axes — none of them is
   * a path feed. A word in front of the code is not its own (`L X+10 F500 M128 F800`: `F500`
   * is the path feed). Read by the built-in commands (`FeedModeTracker::own_word_of` in the Rust crate's `modal.rs`).
   */
  ownWords?: string[];
  /**
   * D7.7. `ownWords` counts for the words in front of the code on its line as well: a control that
   * reads the words of a block in any order (Fagor `S45 M19`: `S` is the angle).
   */
  ownWordsBefore?: boolean;
  /**
   * M10 (WP10.2). The blocks from an `'open'` code to its `'close'` describe a contour a later
   * cycle machines (the Okuma LAP shape between `G81`/`G82`/`G83` and `G80`); they do not move.
   */
  contour?: 'open' | 'close';
  /**
   * M10 review (NC-2). The circle centre or pole of a dialect that writes it in a block of its
   * own (Klartext `CC`): `'set'` on the code whose axis words are the pole, `'use'` on the
   * codes that move around it (`C`, `LP`, `CP`, `CTP`). The axis words of a `'set'` block are
   * a **position** in the program's frame (absolute, or with the incremental prefix relative
   * to the last position), not data, even though the entry keeps `axisWords: 'data'` for the
   * readers that only ask whether the block moves: address arithmetic moves an absolute pole
   * with its axes, extents work out the polar moves from it.
   */
  pole?: 'set' | 'use';
  /**
   * M10 review (NC-6). The code runs another program and hands it the block's words as its
   * arguments (Fanuc `G65`). Unlike a data code (`G10`, `G52`), those arguments may be
   * absolute positions of this program (a probing or protected move), so address arithmetic
   * refuses and lists a block whose call writes a chosen address with a number. Only `true`;
   * usually together with `wordsAreData`.
   *
   * P4b fix batch 3 (review NC-1): also every other code that runs another program or a
   * section of this one and comes back, where no parameter names the program by number
   * (`programNumber`): Klartext `CALL LBL`, `CALL PGM`; Sinumerik `CALL`, `PCALL`, `EXTCALL`;
   * Okuma `CALL`, `MODIN`. Expand Drilling Cycles refuses such a block while a modal cycle is
   * in force (`call_of` in the Rust crate's `cycles.rs`), and the time estimate leaves it out; a cycle entry
   * (`sets.cycle`) is never read as a call.
   */
  call?: boolean;
  /**
   * P4b fix batch 3 (review NC-6). The feed word of a block with this code is the feed of that
   * block only (Klartext `CYCL CALL POS X… Y… Z… F300`: the feed of the move to the cycle's
   * start). The modal interpreter (rule 17, both languages) reads it as the block's feed and
   * puts the feed in force before the block back when the next block starts, so a later move
   * without a feed word runs at the program's feed again. Only `true`.
   */
  blockFeed?: boolean;
  /**
   * The spindle named behind this code is the main spindle from here on (Fagor `#MASTER S2`): the
   * modal interpreter reads the speed in force from the words of that spindle (`S2=1500`). Only
   * `true`.
   */
  namesMainSpindle?: boolean;
  /**
   * M10 review (NC-7). The axis words of this code shift or set the program's coordinate
   * system (Fanuc `G52`, `G92`, the lathe `G50`, `G10`; Sinumerik `TRANS`, `ATRANS`; Okuma
   * `G50`): the absolute positions after it lie in another system than those before it, so
   * the extents start a new group there, and a multiply or divide refuses to scale it. A
   * block that writes no axis word (`G50 S2000`, a clamp) shifts nothing, except where it
   * writes no value at all (`TRANS` alone, a reset). Only `true`.
   */
  shift?: boolean;
  /**
   * P4a integration (plan §7 #299). A block of this shift code whose every axis value is a
   * written zero sets **no** shift: the manual's reset (Klartext cycle 7 with `X+0`, Fanuc
   * `G52` with every axis at zero, Sinumerik `TRANS X0`) or an addition of nothing
   * (`ATRANS X0`). The geometry transforms (the Rust crate's `geom.rs`) then do not refuse the block as a
   * coordinate shift; any other value, a variable, or a code without the flag (`G92 X0` sets
   * the position, which is no reset) still refuses. Only `true`, only with `shift` or a
   * data code of the offset group. Nothing in the app reads it.
   */
  shiftZeroIsNone?: boolean;
  /**
   * P4a fix B1 (NC-15; plan §7 #317). On a code with `frameZeroWords`: the value at which those
   * words read as **no frame** (`"1"`: a scaling factor of 1, Klartext cycle 11 `SCL1` and cycle
   * 26 `X1 Y1`; the TNC 640 cycle manual resets both by the factor 1). Absent: `0`, the reading
   * of the tilts and rotations. Read by the modal interpreter's rule 13 in both languages.
   */
  frameIdentity?: string;
  /**
   * P4a fix B1 (NC-5; plan §7 #312). What the code does to the order the blocks run in, so the
   * geometry transforms know where a straight walk through the program is not what the control
   * does:
   *   - `'jump'`: the block may continue at the label it names (Fanuc and Okuma `GOTO`, Okuma
   *     `IF`, Sinumerik `GOTOF`, `GOTOB`, `GOTO`, `GOTOC`, Klartext `FN 9`–`FN 12`);
   *   - `'label'`: a label of its own, a jump target (Klartext `LBL`), or, in a jump block, the
   *     label it names;
   *   - `'branch'`, `'else'`, `'branch-end'`: a structured condition (Sinumerik `IF`, `ELSE`,
   *     `ENDIF`); an `IF` whose block jumps is a jump;
   *   - `'loop'`, `'loop-end'`: a loop's start and end (Sinumerik `WHILE`/`ENDWHILE`, `FOR`/
   *     `ENDFOR`, `LOOP`/`ENDLOOP`, `REPEAT`/`UNTIL`; Fanuc `DO`/`END`);
   *   - `'repeat'`: with a label behind it, runs the section from that label again (Sinumerik
   *     `REPEAT MARK1 P=2`, `REPEATB`); without one, a loop start (`REPEAT` … `UNTIL`).
   * Block numbers and the dialects' label tokens are labels as written. Read by the Rust crate's
   * `path.rs` (the tracker's flow reading) and `geom.rs`; nothing in the webview reads it.
   */
  flow?: 'jump' | 'label' | 'branch' | 'else' | 'branch-end' | 'loop' | 'loop-end' | 'repeat';
  /**
   * P4a fix B1 (NC-12, owner decision Q-D of 2026-10-16; plan §7 #318). The block describes the
   * workpiece blank for the control's graphics (Klartext `BLK FORM 0.1 Z X… Y… Z…`): its bare
   * axis letter names the tool axis, not a position, and its corners are data. Rotate and mirror
   * leave it as written and say so in one information row (`blank`). Only `true`.
   */
  blank?: boolean;
  /**
   * P4a fix B1 (NC-11; plan §7 #315). A block of this code turns the machine's rotary axes to
   * angles the program does not write (Klartext `PLANE … TURN`/`MOVE`, Fanuc `G53.1`, Sinumerik
   * `CYCLE800` unless its `keepsRotary` parameter is 0; an empty call `CYCLE800()` turns
   * nothing). The rotary axes are then not known until the program writes them absolutely.
   * Only `true`.
   */
  positionsRotary?: boolean;
  /**
   * Phase 4 (P4b prelude; plan §6.3, AD-45). How this drilling cycle runs, as steps the
   * expansion knows; only a cycle with a schema is expanded, every other one is refused and
   * listed. Only on an entry with `sets.cycle` `'start'` or `'define'`, never on a tapping or
   * thread entry (`tapping`, `pitchFeed`, `pitchFeedAmbiguous`); `core/codes/load.ts` drops a
   * schema that breaks a rule of §6.3 whole and reports it, so a broken schema is no schema.
   * Written by P4.6 from the manuals, each one `review: 'pending'` until G10. Read by
   * `expand_of` (the Rust crate's `cycles.rs`); nothing in the webview reads it.
   */
  expand?: CodeExpand;
  /** Phase 4 (P4b prelude; plan §6.3). On a dwell code: how a dwell is written with it. */
  dwell?: DwellForm;
  /**
   * Phase 4 (P4b prelude; plan §6.3). The code or word stops the spindle at an angle, its own
   * value the angle (Sinumerik `SPOS=`): what the `orient` step of an expansion writes. Only
   * `true`.
   */
  orient?: boolean;
  /**
   * v1.2.0 T144. The machine type the code is for, where one database serves both (Sinumerik:
   * only the turning cycles `CYCLE93`, `CYCLE95`, … are marked `lathe`; the milling cycles
   * `POCKET3`, `SLOT1`, … stay unmarked, because a lathe with driven tools runs them too — the
   * owner, 2026-10-22). Its one reader is the cycle form's `cycleEntries`
   * (`core/templates/cycleForm.ts`), which offers a marked entry only to a program of that
   * machine type (the rule of the templates' `machineType`) and an unmarked one, such as a
   * drilling cycle, to every program. Hover, checks and the scripts never read it. Only
   * `'mill'` or `'lathe'`.
   */
  machineType?: 'mill' | 'lathe';
}

/**
 * One dialect's database, as stored in JSON (P6, AD-17: this is what loading and resolving give;
 * the files themselves are read as untyped JSON).
 *
 * A file may name a parent dialect with `extends` and list parent codes it does not have in
 * `remove`, and parent templates in `removeTemplates` by id. The child's entries **replace** the parent's by normalized code — the whole entry,
 * not a field merge, because a reviewer has to be able to read one entry and know what it says.
 * Addresses override by letter, and aliases are re-checked after the merge.
 */
export interface CodeDb {
  /** Database id, e.g. `fanuc`; `profile.codes` names it. */
  dialect: string;
  version: number;
  /** Address letter → what it means, e.g. `X`, `F`, `S`. */
  addresses: Record<string, { label: string; description?: string; /** As [`CodeEntry.review`]. */ review?: 'pending' }>;
  codes: CodeEntry[];
  /**
   * Phase 3 (P3b prelude; Phase 2 plan §7.8, AD-28; Phase 3 plan §6.11). The templates of the
   * database, its parents' merged in by id (`resolve.ts`) and the user's file laid over them
   * (M13), each one checked by `loadTemplates`. Absent when no file of the chain has any. A
   * document's templates are those of its **effective** database (`machines.effective(docId)
   * .codes`), filtered by its profile's machine type (`templatesForMachine`).
   */
  templates?: TemplateDef[];
}

/**
 * What the database knows about one word of a block.
 *
 * `entry` is the code itself (`G83`), `address` the letter it started with (`X` of
 * `X10.`). `unknown` is set when neither was found, so the assistant can say "unknown"
 * instead of staying silent.
 */
export interface CodeLookup {
  entry: CodeEntry | null;
  address?: { letter: string; label: string; description?: string };
  unknown?: boolean;
}
