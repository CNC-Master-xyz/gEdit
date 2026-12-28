// The outline index (plan §5 WP3.5, §7.4): the goldens for every NC fixture, the cases
// the M0 characterization marked as known gaps, and the two properties the incremental
// design rests on — `applyChange` agrees with `reset`, and a one-line edit in a very
// large program re-reads one line.
//
// The second one is asserted as an operation count, not as a millisecond figure. A
// wall-clock budget in a unit test measures the machine as much as the code: the one that
// stood here failed at 63.77 ms against a 50 ms budget with `npm run check` running beside
// it, and passed three times out of three when run alone. The millisecond budget of G7 is
// taken where it means something, against a real editor, in the `m3-perf` scenario.
//
// The goldens live in `tests/fixtures/expected/outline/<fixture>.json`, one file per
// fixture, so the runtime scenarios (`tests/runtime`) and a future profile can be checked against the
// same tables. Regenerate them with `npx vitest run outline -u`.

import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { macroLinesOf } from '$lib/core/codes/macroCalls';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { viewOf } from '../../../../tests/unit/helpers/inspectView';
import { editorText, listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { compileProfile } from './compile';
import { detectProfile } from './detect';
import { OutlineIndex, sameOutlineReading, type OutlineItem } from './outline';
import { validateProfile } from './validate';
import type { CompiledProfile, Profile } from './types';

const GOLDENS = '../../../../tests/fixtures/expected/outline/';
const FANUC = 'fanuc-gcode';
const KLARTEXT = 'heidenhain-klartext';

/** The built-ins, through the same gate the registry uses. */
const BUILTINS: CompiledProfile[] = BUILTIN_PROFILE_JSON.map((raw) => {
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(`a built-in profile does not validate: ${checked.errors.join('; ')}`);
  return compileProfile(checked.profile);
});

function compiled(id: string): CompiledProfile {
  const found = BUILTINS.find((cp) => cp.profile.id === id);
  if (!found) throw new Error(`no profile ${id}`);
  return found;
}

/** A profile built for one rule of a test, on top of a built-in so it stays complete. */
function variant(id: string, patch: (p: Profile) => void): CompiledProfile {
  const profile = structuredClone(compiled(id).profile);
  patch(profile);
  return compileProfile(profile);
}

function index(text: string, cp: CompiledProfile): OutlineIndex {
  const outline = new OutlineIndex(cp);
  outline.reset(text.split('\n'));
  return outline;
}

/** The outline of a fixture as the app builds it: detected profile, editor text. */
function outlineOf(rel: string): { profileId: string; text: string; items: OutlineItem[] } {
  const opened = openFixture(rel);
  if (opened.refused !== null) throw new Error(`${rel} does not open: ${opened.refused}`);
  const profileId = detectProfile(BUILTINS, `/work/${rel}`, opened.text, FANUC);
  const text = editorText(opened.text);
  return { profileId, text, items: index(text, compiled(profileId)).items() };
}

/** The owner's real programs (plan §9.2): their goldens stay unreviewed until they read them. */
const OWNER_PUBLIC = 'nc/owner-public/';

/**
 * JSON with one row per line, so a golden diff stays readable. A golden of one of the
 * owner's programs carries `"ownerReviewed": false` (plan §9.2, owner-public intake step 2).
 */
function format(profileId: string, items: OutlineItem[], rel = ''): string {
  const rows: string[] = [];
  for (const item of items) {
    const { children, ...own } = item;
    rows.push(`    ${JSON.stringify(own)}`);
    for (const child of children ?? []) rows.push(`      ${JSON.stringify(child)}`);
  }
  const list = rows.length > 0 ? `[\n${rows.join(',\n')}\n  ]` : '[]';
  const reviewed = rel.startsWith(OWNER_PUBLIC) ? '  "ownerReviewed": false,\n' : '';
  return `{\n  "profile": ${JSON.stringify(profileId)},\n${reviewed}  "items": ${list}\n}\n`;
}

/**
 * The owner's programs whose map gEdit gets wrong today, with the map they need
 * (`expected/outline/owner-public/_known-gaps.json`). They get no golden — a golden would
 * record the wrong map as the right one — and run as expected failures instead.
 */
interface OutlineGap {
  why: string;
  profile: string;
  tools: [number, string][];
}
const GAPS_FILE = fileURLToPath(new URL(`${GOLDENS}owner-public/_known-gaps.json`, import.meta.url));
const GAPS: Record<string, OutlineGap> = existsSync(GAPS_FILE)
  ? (JSON.parse(readFileSync(GAPS_FILE, 'utf8')) as { gaps: Record<string, OutlineGap> }).gaps
  : {};

/** 1-based number of the first line that reads exactly `content` (trimmed). */
function lineOf(text: string, content: string): number {
  const at = text.split('\n').findIndex((line) => line.trim() === content);
  if (at < 0) throw new Error(`no line "${content}"`);
  return at + 1;
}

/** The item listed for the line that reads `content`, or null. */
function itemFor(rel: string, content: string): OutlineItem | null {
  const { text, items } = outlineOf(rel);
  const line = lineOf(text, content);
  for (const item of items) {
    if (item.line === line) return item;
    for (const child of item.children ?? []) if (child.line === line) return child;
  }
  return null;
}

const openable = listFixtures('nc').filter((rel) => openFixture(rel).refused === null);

describe('outline goldens', () => {
  for (const rel of openable) {
    const gap = GAPS[rel];
    if (gap) {
      // Fails today on purpose; see GAPS. When it passes, replace the entry by a golden.
      it.fails(`${rel} (known gap, see _known-gaps.json)`, () => {
        const { profileId, items } = outlineOf(rel);
        const tools = items
          .flatMap((item) => [item, ...(item.children ?? [])])
          .filter((item) => item.kind === 'tool')
          .map((item) => [item.line, item.tool]);
        expect({ profileId, tools }).toEqual({ profileId: gap.profile, tools: gap.tools });
      });
      continue;
    }
    it(rel, async () => {
      const { profileId, items } = outlineOf(rel);
      await expect(format(profileId, items, rel)).toMatchFileSnapshot(`${GOLDENS}${rel.replace(/^nc\//, '')}.json`);
    });
  }

  it('covers every fixture that opens', () => {
    expect(openable.length).toBeGreaterThanOrEqual(20);
  });

  it('lists a known gap only for a fixture that opens', () => {
    expect(Object.keys(GAPS).filter((rel) => !openable.includes(rel))).toEqual([]);
  });
});

describe('tool changes the M0 parser missed', () => {
  it.each([
    ['nc/fanuc/f02-packed.nc', 'N10T1M6', '1'],
    ['nc/fanuc/O1234', 'N10T1M06', '1'],
    ['nc/fanuc/f02-packed.nc', 'N130M06T2', '2'],
    ['nc/fanuc/f02-packed.nc', 'N180T3G43H3M6', '3'],
    ['nc/fanuc/f03-multi-program.nc', 'T6 G43 H6 M6', '6'],
  ])('%s at "%s" is tool %s', (rel, content, tool) => {
    const item = itemFor(rel, content);
    expect(item?.kind).toBe('tool');
    expect(item?.tool).toBe(tool);
  });

  it('takes the tool from the last T word when M6 stands alone', () => {
    // f03: `T5` on one line, `M6` on the next. A bare `T` is not a tool change itself.
    expect(itemFor('nc/fanuc/f03-multi-program.nc', 'T5')).toBeNull();
    const item = itemFor('nc/fanuc/f03-multi-program.nc', 'M6');
    expect(item?.kind).toBe('tool');
    expect(item?.tool).toBe('5');
  });

  it('never reads a tool change out of a comment', () => {
    expect(itemFor('nc/fanuc/f05-comments-edge.nc', '(T1 M6)')?.kind).toBe('comment');
    expect(itemFor('nc/fanuc/f05-comments-edge.nc', 'G0 Z25. (NEXT: T1 M6)')).toBeNull();
    const { items } = outlineOf('nc/fanuc/f05-comments-edge.nc');
    expect(items.filter((item) => item.kind === 'tool').map((item) => item.tool)).toEqual(['2']);
  });

  it('leaves a Klartext speed change out of the tool list', () => {
    expect(itemFor('nc/heidenhain/h03-speed-only.h', '9 TOOL CALL Z S5000')).toBeNull();
    expect(itemFor('nc/heidenhain/h03-speed-only.h', '12 TOOL CALL S6000 F900')).toBeNull();
    const { items } = outlineOf('nc/heidenhain/h03-speed-only.h');
    expect(items.filter((item) => item.kind === 'tool').map((item) => item.line)).toEqual([4]);
  });

  it('leaves a Klartext speed change out of the tool list, tool number and all', () => {
    // `TOOL CALL 4 S6500` repeats the tool already in the spindle without naming an axis
    // (syntax-heidenhain §5.1): a speed change, not a second call.
    expect(itemFor('nc/heidenhain/h05-tool-axis.h', '5 TOOL CALL 4 S6500')).toBeNull();
    const { items } = outlineOf('nc/heidenhain/h05-tool-axis.h');
    expect(items.filter((item) => item.kind === 'tool').map((item) => item.line)).toEqual([4, 8]);
  });

  it('names the tool axis a sister-tool swap, even when the number repeats', () => {
    // Same tool number, but with its axis this time: the control may swap in a sister
    // tool, so this is a real call and starts a new segment (§5.1).
    const item = itemFor('nc/heidenhain/h05-tool-axis.h', '7 TOOL CALL 4 Z S7000');
    expect(item?.kind).toBe('tool');
    expect(item?.tool).toBe('4');
  });

  it('lists a named and an indexed Klartext tool', () => {
    expect(itemFor('nc/heidenhain/h02-tool-names.h', '5 TOOL CALL "MILL_D10" Z S5000 F800 DL+0.1')?.tool).toBe('"MILL_D10"');
    expect(itemFor('nc/heidenhain/h02-tool-names.h', '14 TOOL CALL QS1 Z S2800')?.tool).toBe('QS1');
    expect(itemFor('nc/heidenhain/h02-tool-names.h', '20 TOOL CALL 12.1 Z S1800 DR-0.02')?.tool).toBe('12.1');
  });
});

describe('the kinds', () => {
  it('reads Fanuc programs, whole-line comments and optional stops', () => {
    const { items } = outlineOf('nc/fanuc/f03-multi-program.nc');
    const kinds = new Map<string, number>();
    for (const item of items) kinds.set(item.kind, (kinds.get(item.kind) ?? 0) + 1);
    expect(kinds.get('program')).toBe(2);
    expect(items.filter((item) => item.kind === 'program').map((item) => item.text)).toEqual(['O3001', 'O3002']);
  });

  it('reads Klartext sections, comments and labels', () => {
    const { items } = outlineOf('nc/heidenhain/h01-3tools.h');
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind === 'section').map((item) => item.text)).toEqual(['ROUGH', 'DRILL', 'FINISH']);
    expect(flat.find((item) => item.kind === 'comment' && item.line === 16)?.text).toBe('FOUR HOLES D8.5');
    // Editor line 47 is `37 LBL 1`: the only label *definition* in the file. The cycle's
    // continuation lines carry no block number of their own, which is why the editor
    // lines run ahead of the block numbers.
    expect(flat.filter((item) => item.kind === 'label').map((item) => item.line)).toEqual([47]);
    // Editor line 32 is `22 CALL LBL 1`, a call, and line 50 is `40 LBL 0`, the end
    // marker of the subprogram — neither one defines a label.
    expect(flat.filter((item) => item.kind === 'subprogram-call').map((item) => [item.line, item.text])).toEqual([
      [32, 'CALL LBL 1'],
    ]);
    expect(flat.some((item) => item.line === 50)).toBe(false);
  });

  // B1 (A5): a Sinumerik jump written without the blank (`GOTOF:20`) has the shape of a label
  // definition, and the map listed a label named `GOTOF`. It is a jump to the main block `:20`.
  it('does not list a Sinumerik jump to a main block as a label', () => {
    const text = 'N10 GOTOF:20\n/1 gotob:20 M30\nGOTO_END:\nLOOP_A: M30\n:20 G0 X0\n';
    const items = index(text, compiled('sinumerik')).items();
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.map((item) => [item.line, item.kind, item.text])).toEqual([
      [2, 'end', 'M30'],
      [3, 'label', 'GOTO_END'],
      [4, 'end', 'LOOP_A: M30'],
    ]);
  });

  // 2026-09 (review finding NC4): the block skip may stand in front of the block number
  // (`/15 L ...`), and a skipped structure block or comment is still one.
  it('reads a Klartext section and comment with the block skip in front of the number', () => {
    const text = '0 BEGIN PGM T MM\n/1 * - SCHRUPPEN F500\n2 / * - SCHLICHTEN\n/3 ; NOTE\n4 END PGM T MM\n';
    const items = index(text, compiled(KLARTEXT)).items();
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind === 'section').map((item) => [item.line, item.text])).toEqual([
      [2, 'SCHRUPPEN F500'],
      [3, 'SCHLICHTEN'],
    ]);
    expect(flat.filter((item) => item.kind === 'comment').map((item) => [item.line, item.text])).toEqual([[4, 'NOTE']]);
  });

  it('lists the program header and the program end', () => {
    const { items } = outlineOf('nc/heidenhain/h01-3tools.h');
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.find((item) => item.kind === 'program')?.text).toBe('BEGIN PGM H01_3TOOLS MM');
    expect(flat.filter((item) => item.kind === 'end').map((item) => [item.line, item.text])).toEqual([
      [46, 'M30'],
      [51, 'END PGM'],
    ]);
  });

  it('lists a Fanuc subprogram call and the program end', () => {
    const { items } = outlineOf('nc/fanuc/f01-mill-3tools.nc');
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind === 'subprogram-call').map((item) => item.text)).toEqual(['M98 P2000']);
    expect(flat.filter((item) => item.kind === 'end').map((item) => item.text)).toEqual(['M30']);
    // `M0` and `M1` still win over the program-end rule that stands behind them.
    expect(flat.filter((item) => item.kind === 'stop').map((item) => item.text)).toEqual(['M1', 'M1']);
  });

  // `syntax.programNames` (§7.16): a Fanuc program named `<NAME>` instead of numbered.
  it('lists a named program as written, and a name that holds T12 or M30 as neither a tool nor an end', () => {
    const lathe = compiled('fanuc-lathe');
    const text = ['%', '<SHAFT_T12-A> (OD PIN)', 'T0101', 'M98 <GROOVE_M30> L2', 'G65<CHAMFER_F12>A1.', 'M30', '<GROOVE_M30>', 'G01 U-4. F0.08', 'M99', '%'].join('\n');
    const items = index(text, lathe).items();
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.map((item) => `${item.kind}@${item.line}: ${item.text}`)).toEqual([
      'program@2: <SHAFT_T12-A>',
      'tool@3: T1',
      'subprogram-call@4: M98 <GROOVE_M30> L2',
      'subprogram-call@5: G65<CHAMFER_F12>',
      'end@6: M30',
      'program@7: <GROOVE_M30>',
      'end@9: M99',
    ]);
    expect(index(text, lathe).toolLines()).toEqual([3]);
  });

  // 5c-19: Fanuc 30i-B B-64484EN, p. 1146 to 1148; `M98 Q30` has no such form with M198.
  it.each([FANUC, 'fanuc-lathe'])('lists the external call M198 of %s with its program or its name', (id) => {
    const text = ['O1', 'M198 P1234', 'G0 X1. M0198P1234 L3', 'M198 <PART_M30> L2', 'M198', 'M198 P#1', 'M198 Q30', 'M1980 P5', '(M198 P7)', 'M30'].join('\n');
    const flat = index(text, compiled(id))
      .items()
      .flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind !== 'program' && item.kind !== 'comment').map((item) => `${item.kind}@${item.line}: ${item.text}`)).toEqual([
      'subprogram-call@2: M198 P1234',
      'subprogram-call@3: M0198P1234 L3',
      'subprogram-call@4: M198 <PART_M30> L2',
      'end@10: M30',
    ]);
  });

  it('never reads a program or a call out of a comment, and keeps the blanks a comment leaves', () => {
    const fanuc = compiled(FANUC);
    const flat = index(['(<NOT_A_PROGRAM>)', 'G1 X1. (M98 <NOT_A_CALL>)', 'M98 <SUB_A> (X) L2'].join('\n'), fanuc)
      .items()
      .flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind === 'program' || item.kind === 'subprogram-call').map((item) => item.text)).toEqual([
      // The call rule's `\s*` runs over the comment, which the map always showed as blanks.
      'M98 <SUB_A>     L2',
    ]);
  });

  it('marks M0 and M1 as stops', () => {
    const { items } = outlineOf('nc/fanuc/f01-mill-3tools.nc');
    const flat = items.flatMap((item) => [item, ...(item.children ?? [])]);
    expect(flat.filter((item) => item.kind === 'stop').map((item) => item.text)).toEqual(['M1', 'M1']);
  });

  // Source review §6 low finding: `end` and `label` rules run over the masked line (§7.4),
  // so a comment sitting between the label and the end code used to come back as blanks.
  it('shows a comment inside an Okuma NEND line, not the blanks the mask left behind', () => {
    const { items } = outlineOf('nc/okuma/o06-nend-comment.MIN');
    const end = items.find((item) => item.kind === 'end');
    expect(end?.text).toBe('NEND (UNLOAD) M02');
  });
});

describe('tool labels', () => {
  it('takes the trailing comment of the call line first', () => {
    expect(itemFor('nc/fanuc/f05-comments-edge.nc', 'T2 M6 (D8 DRILL)')?.text).toBe('T2 — D8 DRILL');
    expect(itemFor('nc/heidenhain/h01-3tools.h', '5 TOOL CALL 1 Z S3000 F800 ; D10 END MILL')?.text).toBe('T1 — D10 END MILL');
  });

  it('otherwise takes the nearest comment above, then below', () => {
    expect(itemFor('nc/fanuc/f01-mill-3tools.nc', 'T1 M6')?.text).toBe('T1 — CONTOUR ROUGH');
    expect(itemFor('nc/fanuc/f01-mill-3tools.nc', 'T2 M6')?.text).toBe('T2 — SPOT AND PECK DRILL');
    expect(itemFor('nc/heidenhain/h01-3tools.h', '16 TOOL CALL 2 Z S2400')?.text).toBe('T2 — FOUR HOLES D8.5');
    // Nothing above within three lines but a section heading, so that one describes it.
    expect(itemFor('nc/heidenhain/h01-3tools.h', '25 TOOL CALL 3 Z S5000 F600 DR-0.02')?.text).toBe('T3 — FINISH');

    const below = index('T1 M6\n(FACE MILL)\nS1000 M3\n', compiled(FANUC));
    expect(below.items()[0].text).toBe('T1 — FACE MILL');
  });

  // 2026-09 (review finding NC7): `M6 T0` on one line unloads the spindle, and so does the
  // same unload split over two lines, the `T0` preselected and `M6` alone below it.
  it('lists no tool T0 for an unload, on one line or split over two', () => {
    const cp = compiled(FANUC);
    const tools = (text: string) =>
      index(text, cp)
        .items()
        .filter((item) => item.kind === 'tool')
        .map((item) => [item.line, item.text]);
    const split = '%\nO1\nT1 M6 (EM10)\nS1000 M3\nG1 X1 F100\nT0\nM6\nT2 M6 (DRILL)\nM30\n%\n';
    expect(tools(split)).toEqual([
      [3, 'T1 — EM10'],
      [8, 'T2 — DRILL'],
    ]);
    expect(tools(split.replace('T0\nM6\n', 'M6 T0\n'))).toEqual([
      [3, 'T1 — EM10'],
      [7, 'T2 — DRILL'],
    ]);
    // A preselected tool that is not the unload is still loaded by the `M6` below it.
    expect(tools('T0\nT3\nM6\n')).toEqual([[3, 'T3']]);
  });

  // v1.2.0 manual-check fix round (D3-4c): the Fanuc mill choice "T on the M6 line is the
  // next tool" loads the T written before the M6 line; `M6 T0` then loads that tool too, and
  // the `T0` it preselects makes the next M6 an unload.
  it('with toolFrom last-before, lists the tool selected before each M6', () => {
    const cp = variant(FANUC, (p) => {
      p.toolCall.toolFrom = 'last-before';
    });
    const tools = (text: string) =>
      index(text, cp)
        .items()
        .filter((item) => item.kind === 'tool')
        .map((item) => [item.line, item.text]);
    expect(tools('T1\nM6 T2\nG1 X1 F100\nM6 T3\nG1 X2\nM6 T0\nG1 X3\nM6\nT4 M6\n')).toEqual([
      [2, 'T1'],
      [4, 'T2'],
      [6, 'T3'],
    ]);
    // Line 9's `T4` is only preselected: its M6 still loads the pending `T0`.
    // The same program read with the default choice: the T on the line is the tool.
    const loaded = index('T1\nM6 T2\nG1 X1 F100\nM6 T3\n', compiled(FANUC))
      .items()
      .filter((item) => item.kind === 'tool')
      .map((item) => [item.line, item.text]);
    expect(loaded).toEqual([
      [2, 'T2'],
      [4, 'T3'],
    ]);
  });

  // D7.3: `toolCall.next`, the tool a change selects for the one after it (Brother `G100 T1 L2`).
  it('loads the tool the change before selected, when a change writes none', () => {
    const tools = (cp: CompiledProfile, text: string) =>
      index(text, cp)
        .items()
        .filter((item) => item.kind === 'tool')
        .map((item) => [item.line, item.text, item.tool]);
    const next = variant(FANUC, (p) => {
      p.toolCall.next = '(?<![A-Z])L(?<tool>\\d+|[#\\[]\\S*)';
    });
    const program = 'T1\nM6 L2\nG1 X1. F100\nM6 X0. Y0.\nM6 T3 L#5\nM6\nT4\nM6 L0\nM6\nL7\nM6 T8 (L9)\nM6\n';
    // `L#5` is a tool that is not known, `L0` empties the spindle; an L off a change line is none.
    expect(tools(next, program)).toEqual([
      [2, 'T1', '1'],
      [4, 'T2', '2'],
      [5, 'T3', '3'],
      [6, 'L#5', undefined],
      [8, 'T4', '4'],
      [11, 'T8 — L9', '8'],
      [12, 'T8', '8'],
    ]);
    // Without the field the second change loads the first tool again.
    expect(tools(compiled(FANUC), 'T1\nM6 L2\nM6\n')).toEqual([
      [2, 'T1', '1'],
      [3, 'T1', '1'],
    ]);
  });

  // Owner decision of 2026-10-08 (M9-1): in a block with two `T` words and `M6` the first
  // `T` is the tool loaded (`T01 T00 M6`); only a first `T0` makes the block an unload.
  it('loads the first T of a block with two T words', () => {
    const cp = compiled(FANUC);
    const tools = (text: string) =>
      index(text, cp)
        .items()
        .filter((item) => item.kind === 'tool')
        .map((item) => [item.line, item.text]);
    expect(tools('T01 T00 M6\nG1 X1 F100\nT2 T5 M6\n')).toEqual([
      [1, 'T1'],
      [3, 'T2'],
    ]);
    expect(tools('T00 T01 M6\nT1 M6\n')).toEqual([[2, 'T1']]);
  });

  it('looks three lines up and two down, and no further', () => {
    const cp = compiled(FANUC);
    expect(index('(FAR)\n\n\nT1 M6\n', cp).items().at(-1)?.text).toBe('T1 — FAR');
    expect(index('(FAR)\n\n\n\nT1 M6\n', cp).items().at(-1)?.text).toBe('T1');
    expect(index('T1 M6\n\n(BELOW)\n', cp).items()[0].text).toBe('T1 — BELOW');
    expect(index('T1 M6\n\n\n(BELOW)\n', cp).items()[0].text).toBe('T1');
  });

  // Naming a tool after somebody else's comment is the single most damaging thing a
  // program map can say: `T5 — T6  D6 BALL END MILL` tells the operator that the D12 flat
  // end mill is a D6 ball nose.
  it('never labels a tool with another tool\'s comment', () => {
    const cp = compiled(FANUC);
    const header = ['O1001 (PLATE)', '(T5  D12 FLAT END MILL)', '(T6  D6 BALL END MILL)', 'G21 G90', 'T5', 'M6'];
    const item = index(header.join('\n'), cp).items().find((row) => row.kind === 'tool');
    expect(item?.text).toBe('T5 — D12 FLAT END MILL');
  });

  it('does not take the program title for a tool description', () => {
    const cp = compiled(FANUC);
    expect(index('O1002(PACKED WORDS)\nN10T1M6\n', cp).items().at(-1)?.text).toBe('T1');
    // A comment line of its own above the program header is still out of reach.
    expect(index('(ROUGH)\nO1002 (TITLE)\nT1 M6\n', cp).items().at(-1)?.text).toBe('T1');
  });

  it('drops the tool number from a comment that names this very tool', () => {
    const cp = compiled(FANUC);
    expect(index('(T4  D16 FACE MILL)\nG21 G90\nT4 M6\n', cp).items().at(-1)?.text).toBe('T4 — D16 FACE MILL');
    expect(index('(T04 D16 FACE MILL)\nT4 M6\n', cp).items().at(-1)?.text).toBe('T4 — D16 FACE MILL');
  });

  it('falls back to the header tool list, and only after the comments nearby', () => {
    const cp = compiled(FANUC);
    const list = ['(T1  D10 FLAT END MILL)', '(T2  M8X1.25 TAP)', 'G21 G90'];
    // Nothing within reach of the second tool change but the list at the top.
    const far = index([...list, 'T1 M6', 'S3000 M3', 'G0 X0.', 'M5', 'T2 M6'].join('\n'), cp);
    expect(far.items().filter((row) => row.kind === 'tool').map((row) => row.text)).toEqual([
      'T1 — D10 FLAT END MILL',
      'T2 — M8X1.25 TAP',
    ]);
    // A comment of its own wins over the list: it names the operation, not the tool.
    const near = index([...list, '(CONTOUR ROUGH)', 'T1 M6'].join('\n'), cp);
    expect(near.items().at(-1)?.text).toBe('T1 — CONTOUR ROUGH');
  });

  it('stops the scan at the tool change before it', () => {
    const cp = compiled(FANUC);
    const text = ['T1 M6 (D10 END MILL)', 'S3000 M3', 'T2 M6'].join('\n');
    expect(index(text, cp).items().map((row) => row.text)).toEqual(['T1 — D10 END MILL', 'T2']);
  });

  it('skips a decorative banner line (toolList.commentFilter)', () => {
    const cp = compiled(FANUC);
    expect(index('(------------)\nT1 M6\n', cp).items().at(-1)?.text).toBe('T1');
    expect(index('(=====)\n(ROUGHING)\nT1 M6\n', cp).items().at(-1)?.text).toBe('T1 — ROUGHING');
  });

  it('does not take the name of a cycle parameter for a tool description', () => {
    const index = new OutlineIndex(compiled(KLARTEXT));
    index.reset([
      '1 TOOL CALL 5 Z S300',
      '2 CYCL DEF 200 DRILLING ~',
      '   Q200=2 ;SET-UP CLEARANCE ~',
      '   Q201=-20 ;DEPTH',
      '3 L X+0 Y+0 R0 FMAX M99',
      '4 TOOL CALL 6 Z S400',
      '5 ; D12 CUTTER',
    ]);
    expect(index.items().filter((item) => item.kind === 'tool').map((item) => item.text)).toEqual(['T5', 'T6 — D12 CUTTER']);
  });

  it('honours description: above, below and trailing', () => {
    const above = variant(FANUC, (p) => {
      p.toolList = { ...p.toolList, description: 'above' };
    });
    expect(index('T1 M6 (TRAILING)\n', above).items()[0].text).toBe('T1');
    expect(index('(ABOVE)\nT1 M6 (TRAILING)\n', above).items().at(-1)?.text).toBe('T1 — ABOVE');

    const below = variant(FANUC, (p) => {
      p.toolList = { ...p.toolList, description: 'below' };
    });
    expect(index('(ABOVE)\nT1 M6 (TRAILING)\n(BELOW)\n', below).items().at(-1)?.text).toBe('T1 — BELOW');

    const trailing = variant(FANUC, (p) => {
      p.toolList = { ...p.toolList, description: 'trailing' };
    });
    expect(index('(ABOVE)\nT1 M6\n', trailing).items().at(-1)?.text).toBe('T1');
  });

  it('drops leading zeros and can collapse lathe offset digits', () => {
    expect(index('T01 M6\n', compiled(FANUC)).items()[0].text).toBe('T1');

    const lathe = variant(FANUC, (p) => {
      p.toolList = { ...p.toolList, description: 'auto', collapseOffsetDigits: true };
    });
    const item = index('T0101 M6\n', lathe).items()[0];
    expect(item.text).toBe('T1');
    expect(item.tool).toBe('0101');

    const keepZeros = variant(FANUC, (p) => {
      p.toolList = { description: 'auto', dropLeadingZeros: false };
    });
    expect(index('T01 M6\n', keepZeros).items()[0].text).toBe('T01');
  });

  // Owner decision 3 (2026-09-27): a five-digit Fanuc lathe `T` word is a 3-digit tool
  // plus a 2-digit offset, extending `T101`/`T1234`'s 1+2 and 2+2 split by one more digit
  // each way. `tool_list.py` reads the same `toolCall.tool` pattern (`test_tool_list.py`).
  it('splits a Fanuc lathe T word into a tool and an offset, one to five digits', () => {
    const lathe = compiled('fanuc-lathe');
    expect(index('T1 M8\n', lathe).items()[0].tool).toBe('1');
    expect(index('T12 M8\n', lathe).items()[0].tool).toBe('12');
    expect(index('T101 M8\n', lathe).items()[0].tool).toBe('1');
    expect(index('T0101 M8\n', lathe).items()[0].tool).toBe('01');
    expect(index('T1234 M8\n', lathe).items()[0].tool).toBe('12');
    // M12.5 decision 1 (the owner, 2026-10-08): with no machine T12345 = tool 12, offset
    // 345 (`byLength`); the 3 + 2 reading of 2026-09-27 is the `offset2` machine setting.
    expect(index('T12345 M8\n', lathe).items()[0].tool).toBe('12');
  });

  it('reads a Fanuc lathe offset cancel at every digit count, including five', () => {
    const lathe = compiled('fanuc-lathe');
    // `T0100` cancels station 1's offset; `T12000` cancels tool 12's offset the same way
    // (M12.5 decision 1: five digits are 2 + 3 with no machine). Neither is a tool change.
    expect(index('G00 X100. Z100. T0100\n', lathe).items()).toEqual([]);
    expect(index('G00 X100. Z100. T12000\n', lathe).items()).toEqual([]);
  });

  it('leaves a six-digit T word alone: not a Fanuc lathe tool-and-offset form', () => {
    // Owner decision 3 only reaches five digits. A sixth digit is outside every rule the
    // trigger knows, so the word is never read as a tool change or a preselect at all —
    // the value is left exactly as written, per the NC-correctness rule.
    const lathe = compiled('fanuc-lathe');
    const withSix = index('T123456 M8\n', lathe).items();
    expect(withSix).toEqual([]);
  });

  // G10 M8: with tool management a quoted value is a tool's name, and `T="007"` is not the
  // magazine place `T7`. The name keeps its zeros, and its quotes because it is all digits,
  // and it is never labelled by a header comment that describes tool 7.
  it('keeps a quoted name apart from a tool number, digits and all', () => {
    const text = '; T7 FACE MILL D63\nN160 T7 D1\nN170 G1 X40 F0.1\nN180 T="007" D1\nN190 T="ROUGH_80" D1\n';
    const tools = index(text, compiled('sinumerik'))
      .items()
      .filter((item) => item.kind === 'tool');
    expect(tools.map((item) => [item.tool, item.text])).toEqual([
      ['7', 'T7 — FACE MILL D63'],
      ['"007"', '"007"'],
      ['"ROUGH_80"', 'ROUGH_80'],
    ]);
  });
});

describe('the tree and the segments', () => {
  const text = [
    'O1000 (MAIN)', // 1 program
    '(HEADER)', //     2 comment, before any tool
    'T1 M6', //        3 tool
    'G0 X0.', //       4
    '(FINISH PASS)', //5 comment, inside the T1 segment
    'M1', //           6 stop
    'T2 M6', //        7 tool
    'X10.', //         8
    'O2000 (SUB)', //  9 program: closes the T2 segment
    'M99', //         10
    '', //            11
  ].join('\n');
  const outline = index(text, compiled(FANUC));

  it('keeps tools and programs at the top level and nests what is inside a segment', () => {
    expect(outline.items().map((item) => [item.kind, item.line, item.endLine])).toEqual([
      ['program', 1, 8],
      ['comment', 2, undefined],
      ['tool', 3, 6],
      ['tool', 7, 8],
      ['program', 9, 11],
      ['end', 10, undefined],
    ]);
    expect(outline.items()[2].children?.map((child) => [child.kind, child.line])).toEqual([
      ['comment', 5],
      ['stop', 6],
    ]);
    // A comment in front of the first tool call has no segment to belong to.
    expect(outline.items()[1].children).toBeUndefined();
  });

  it('lists the tool lines ascending', () => {
    expect(outline.toolLines()).toEqual([3, 7]);
  });

  it('answers itemAt with the innermost item that covers the line', () => {
    expect(outline.itemAt(1)?.kind).toBe('program');
    expect(outline.itemAt(2)?.line).toBe(2);
    expect(outline.itemAt(4)?.line).toBe(3);
    expect(outline.itemAt(5)?.line).toBe(5);
    expect(outline.itemAt(6)?.kind).toBe('stop');
    expect(outline.itemAt(8)?.line).toBe(7);
    expect(outline.itemAt(10)?.kind).toBe('end'); // `M99`, inside the program that ends there
    expect(new OutlineIndex(compiled(FANUC)).itemAt(1)).toBeNull();
  });

  it('closes a Klartext section before the next section, tool or program', () => {
    const klartext = index(
      ['0 BEGIN PGM A MM', '1 * - ROUGH', '2 TOOL CALL 1 Z S100', '3 L X+0', '4 * - FINISH', '5 TOOL CALL 2 Z S200', '6 END PGM A MM'].join('\n'),
      compiled(KLARTEXT),
    );
    const flat = klartext.items().flatMap((item) => [item, ...(item.children ?? [])]);
    // A heading that announces the next tool call is closed by that call, so it stays the
    // caption it is; a heading inside a segment ends where the segment does.
    expect(flat.filter((item) => item.kind === 'section').map((item) => [item.line, item.endLine])).toEqual([
      [2, 2],
      [5, 5],
    ]);
    expect(klartext.items().filter((item) => item.kind === 'tool').map((item) => [item.line, item.endLine])).toEqual([
      [3, 5],
      [6, 7],
    ]);
  });
});

describe('applyChange', () => {
  const cp = compiled(FANUC);
  const base = ['O1000', '(ONE)', 'T1 M6', 'G0 X0.', '(TWO)', 'T2 M6', 'M1', 'M30'];

  /** `reset` over the same lines, which is what `applyChange` has to agree with. */
  function expected(lines: string[]): string {
    return JSON.stringify(index(lines.join('\n'), cp).items());
  }

  it('replaces a range and reports what reset would', () => {
    const outline = new OutlineIndex(cp);
    outline.reset([...base]);
    outline.applyChange(3, 4, ['T7 M6']);
    const lines = [...base];
    lines.splice(2, 2, 'T7 M6');
    expect(JSON.stringify(outline.items())).toBe(expected(lines));
    expect(outline.toolLines()).toEqual([3, 5]);
  });

  it('handles an insertion, a deletion and an append', () => {
    const outline = new OutlineIndex(cp);
    const lines = [...base];
    outline.reset([...lines]);

    outline.applyChange(2, 1, ['(NEW)', 'T9 M6']); // insert before line 2
    lines.splice(1, 0, '(NEW)', 'T9 M6');
    expect(JSON.stringify(outline.items())).toBe(expected(lines));

    outline.applyChange(1, 2, []); // delete the first two lines
    lines.splice(0, 2);
    expect(JSON.stringify(outline.items())).toBe(expected(lines));

    outline.applyChange(lines.length + 1, lines.length, ['(TAIL)']);
    lines.push('(TAIL)');
    expect(JSON.stringify(outline.items())).toBe(expected(lines));
  });

  it('takes an insertion far larger than an argument list', () => {
    const outline = new OutlineIndex(cp);
    outline.reset([...base]);
    const pasted = ['(PASTED)', 'T4 M6', ...Array.from({ length: 200_000 }, (_, i) => `G1 X${i}. F800.`)];
    outline.applyChange(2, 1, pasted);
    expect(outline.toolLines()).toEqual([3, 200_005, 200_008]);
    expect(outline.items().at(-1)?.line).toBe(200_008);
  });

  it('clamps a range that is out of bounds instead of throwing', () => {
    const outline = new OutlineIndex(cp);
    outline.reset(['T1 M6']);
    outline.applyChange(-5, 99, ['T2 M6']);
    expect(outline.items().map((item) => item.tool)).toEqual(['2']);
  });

  /** A deterministic 32-bit PRNG, so a failure can be replayed. */
  function rng(seed: number): () => number {
    let state = seed >>> 0;
    return () => {
      state = (state * 1664525 + 1013904223) >>> 0;
      return state / 0x100000000;
    };
  }

  it('gives the same result as reset over 1,000 random edits', () => {
    const pool = ['O1000', '(ROUGH)', 'T1 M6', 'T2', 'G0 X0. Y0.', 'M1', '(T3 M6)', 'M06T4', 'G1 Z-1. F200. (CUT)', '', 'M30', 'N50 (ROUGHING)'];
    const random = rng(20260920);
    const outline = new OutlineIndex(cp);
    const lines = [...base];
    outline.reset([...lines]);

    for (let step = 0; step < 1000; step++) {
      const start = 1 + Math.floor(random() * lines.length);
      const removed = Math.floor(random() * 3);
      const endOld = Math.min(lines.length, start + removed - 1);
      const inserted = Math.floor(random() * 3);
      const fresh: string[] = [];
      for (let i = 0; i < inserted; i++) fresh.push(pool[Math.floor(random() * pool.length)]);

      const removedCount = Math.max(0, endOld - start + 1);
      // A Monaco model always holds at least one line, so the index is never asked to
      // describe an empty document.
      if (lines.length - removedCount + fresh.length === 0) continue;

      outline.applyChange(start, endOld, fresh);
      lines.splice(start - 1, removedCount, ...fresh);

      if (JSON.stringify(outline.items()) !== expected(lines)) {
        throw new Error(`step ${step} differs\n${JSON.stringify(lines)}\n${JSON.stringify(outline.items())}\n${expected(lines)}`);
      }
    }
    expect(lines.length).toBeGreaterThan(0);
  });
});

describe('the cost of an edit', () => {
  const cp = compiled(FANUC);
  const LINES = 300_000;

  function bigProgram(): string[] {
    const block = ['(ROUGHING)', 'T1 M6', 'S4800 M3', 'G0 X-15. Y-10.', 'G43 Z25. H1 M8', 'G1 Z-5. F400.', 'X110. F1500.', 'Y90.', 'M1', 'M9'];
    const lines: string[] = ['%', 'O1001 (BIG)'];
    while (lines.length < LINES) lines.push(block[lines.length % block.length]);
    return lines;
  }

  /**
   * The profile with a counter on the one regex `classify` runs for every line it reads.
   *
   * What the incremental design promises is an *operation count*, not a millisecond
   * figure: a one-line edit re-reads one line. Counting it says exactly that and says it
   * the same way on an idle laptop and on a loaded CI machine — a wall-clock budget here
   * failed at 63 ms against 50 ms while `npm run check` was running beside it, which is
   * noise about the machine and not about the index. The millisecond budget of G7 is
   * measured where it belongs, against a real editor, by the `m3-perf` scenario.
   */
  function counting(): { profile: CompiledProfile; lines: () => number } {
    const real = cp.re.toolTrigger;
    let read = 0;
    const toolTrigger = {
      test(text: string): boolean {
        read++;
        return real.test(text);
      },
    } as RegExp;
    return { profile: { ...cp, re: { ...cp.re, toolTrigger } }, lines: () => read };
  }

  it('re-reads one line after a one-line change, however long the program is', () => {
    const { profile, lines } = counting();
    const outline = new OutlineIndex(profile);
    outline.reset(bigProgram());
    outline.items();
    expect(outline.toolLines().length).toBeGreaterThan(1000);

    const before = lines();
    outline.applyChange(1000, 1000, ['X1. F1200.']);
    outline.items();
    expect(lines() - before).toBe(1);

    // And an insertion reads the inserted lines, not the ones it moved down.
    const inserted = lines();
    outline.applyChange(2000, 1999, ['T7 M6', '(NEW)']);
    outline.items();
    expect(lines() - inserted).toBe(2);
    expect(outline.itemAt(2000)?.tool).toBe('7');
  });

  /**
   * `toolCall.ignore` is asked only where its answer can matter: a line that triggers a
   * tool change or names a tool. Fanuc's pattern ("the first T of the line is T0", owner
   * answer 2026-10-08) tests a lookahead at every character; WebKit ran it on every line of
   * the 10 MB program at ~0.7 s, the first build of the map outlasted the scenario's pause,
   * and the first tab switch away from that program took 140-160 ms against 100
   * (`m1-perf-open`). V8 runs the pattern fast enough that a millisecond budget here would
   * not see that, so this is counted, like the edit above.
   */
  it('asks toolCall.ignore only on lines that trigger or name a tool', () => {
    const real = cp.re.toolIgnore;
    expect(real).toBeDefined();
    let asked = 0;
    const toolIgnore = {
      test(text: string): boolean {
        asked++;
        return real!.test(text);
      },
    } as RegExp;
    const lines = bigProgram();
    // The shape of the scenario's program as well: long runs of moves without a T or an M6.
    for (let i = 1000; i < 200_000; i++) lines[i] = `G1 X${i % 100}.5 Y${i % 80}. Z-1.2345 F800.`;
    lines.push('T0 M6', 'T01 T00 M6', 'G0 T0');
    const outline = new OutlineIndex({ ...cp, re: { ...cp.re, toolIgnore } });
    outline.reset(lines);
    const toolish = lines.filter((line) => cp.re.toolTrigger.test(line) || cp.re.tool.test(line)).length;
    expect(asked).toBe(toolish);
    expect(asked).toBeLessThan(lines.length / 5);
    // Where it is asked, it still decides: `T0 M6` unloads, `T01 T00 M6` loads tool 01.
    const tools = outline.toolLines();
    expect(tools).not.toContain(lines.length - 2);
    expect(tools).toContain(lines.length - 1);
    expect(outline.itemAt(lines.length - 1)?.tool).toBe('01');
  });

  it('aggregates once and hands the same tree out again until something changes', () => {
    const outline = new OutlineIndex(cp);
    outline.reset(bigProgram());
    const tree = outline.items();
    expect(outline.items()).toBe(tree);
    expect(outline.toolLines()).toBe(outline.toolLines());

    outline.applyChange(1000, 1000, ['X1. F1200.']);
    expect(outline.items()).not.toBe(tree);
  });
});

// T136: the last stage of the first build, the aggregation of the marks into the tree, runs in
// steps, and a tree built in steps is the tree built at once. The steps are counted in lines
// and in marks that say something, so nothing here reads a clock.
describe('aggregating in steps (T136)', () => {
  /** What an index answers, whole: the tree and the tool lines. */
  function answer(outline: OutlineIndex): string {
    return JSON.stringify([outline.items(), outline.toolLines()]);
  }

  /** Runs the steps to the end and says how many there were. */
  function finishInSteps(outline: OutlineIndex, lines: number, marks: number): number {
    let steps = 0;
    while (!outline.aggregateSome(lines, marks)) {
      steps++;
      if (steps > 1_000_000) throw new Error('the aggregation does not end');
    }
    return steps + 1;
  }

  const SIZES: [number, number][] = [[1, 1], [2, 1], [7, 3], [50, 5], [20_000, 400]];

  it.each(openable.map((rel) => [rel]))('%s: the tree built in steps is the tree built at once, for every step size', (rel) => {
    const { profileId, text } = outlineOf(rel);
    const cp = compiled(profileId);
    const whole = answer(index(text, cp));
    for (const [lines, marks] of SIZES) {
      const outline = index(text, cp);
      finishInSteps(outline, lines, marks);
      expect(answer(outline), `steps of ${lines} lines and ${marks} marks`).toBe(whole);
    }
  });

  it('really is in steps: a small run does not finish a program with many marks', () => {
    const lines = ['O1000', ...Array.from({ length: 40 }, (_, i) => (i % 4 === 0 ? `T${i + 1} M6 (TOOL ${i})` : 'G1 X1.'))];
    const outline = new OutlineIndex(compiled(FANUC));
    outline.reset(lines);
    expect(outline.aggregateSome(1_000_000, 5)).toBe(false);
    expect(outline.aggregating).toBe(true);
    // 11 marks (the program line and ten tool lines) in steps of 5: two more steps.
    expect(outline.aggregateSome(1_000_000, 5)).toBe(false);
    expect(outline.aggregateSome(1_000_000, 5)).toBe(true);
    expect(outline.aggregating).toBe(false);
    expect(outline.toolLines()).toHaveLength(10);
  });

  it('counts empty lines against the line run, so a long run of moves is covered in a few steps', () => {
    const outline = new OutlineIndex(compiled(FANUC));
    outline.reset(['T1 M6', ...Array.from({ length: 999 }, () => 'G1 X1. Y2.')]);
    expect(finishInSteps(outline, 250, 400)).toBe(4);
  });

  it('answers the finished tree from items() and toolLines() mid-way, and the same tree afterwards', () => {
    const lines = ['O1000', '(ROUGH)', 'T1 M6', 'G0 X0.', 'M1', 'T2 M6', 'X10.', 'M30'];
    const outline = new OutlineIndex(compiled(FANUC));
    outline.reset(lines);
    expect(outline.aggregateSome(3, 1)).toBe(false);
    const whole = answer(index(lines.join('\n'), compiled(FANUC)));
    expect(answer(outline)).toBe(whole);
    expect(outline.aggregateSome(1, 1)).toBe(true);
    expect(answer(outline)).toBe(whole);
  });

  // The walk has read the marks before `at`, and a tool call among them looked two marks
  // further down for its description: a change from `at + 2` on cannot have reached it.
  it('goes on after a change below what it has read, and starts again after one that may have reached it', () => {
    const lines = ['O1000', 'T1 M6', '(ONE)', 'G1 X1.', 'G1 X2.', 'G1 X3.', 'G1 X4.', 'T2 M6', 'G1 X5.', '(TWO)'];
    const make = (): OutlineIndex => {
      const outline = new OutlineIndex(compiled(FANUC));
      outline.reset(lines);
      // Reads the first three lines: `O1000`, `T1 M6` and `(ONE)`.
      expect(outline.aggregateSome(3, 1_000_000)).toBe(false);
      return outline;
    };
    const finished = (edit: (o: OutlineIndex, l: string[]) => void): { again: boolean; outline: OutlineIndex; lines: string[] } => {
      const outline = make();
      const own = [...lines];
      edit(outline, own);
      const again = !outline.aggregating;
      finishInSteps(outline, 2, 1);
      return { again, outline, lines: own };
    };
    const same = (r: { outline: OutlineIndex; lines: string[] }): boolean =>
      answer(r.outline) === answer(index(r.lines.join('\n'), compiled(FANUC)));

    // The walk is at mark 3 (marks 0..2 read), so a change from mark 5 (line 6) on is below it.
    const below = finished((o, l) => {
      l[5] = 'T9 M6';
      o.applyChange(6, 6, ['T9 M6']);
    });
    expect(below.again).toBe(false);
    expect(same(below)).toBe(true);

    // Mark 4 (line 5) is the second below the last mark read: the tool call on line 2 could have taken its description from it.
    const edge = finished((o, l) => {
      l[4] = '(NEW)';
      o.applyChange(5, 5, ['(NEW)']);
    });
    expect(edge.again).toBe(true);
    expect(same(edge)).toBe(true);

    const inside = finished((o, l) => {
      l[1] = 'T7 M6';
      o.applyChange(2, 2, ['T7 M6']);
    });
    expect(inside.again).toBe(true);
    expect(same(inside)).toBe(true);

    // A line inserted above shifts every row below it: start again, and the rows are right.
    const inserted = finished((o, l) => {
      l.splice(0, 0, '(HEAD)');
      o.applyChange(1, 0, ['(HEAD)']);
    });
    expect(inserted.again).toBe(true);
    expect(same(inserted)).toBe(true);

    // A line appended at the end is below the walk as well.
    const appended = finished((o, l) => {
      l.push('M30');
      o.applyChange(l.length, l.length - 1, ['M30']);
    });
    expect(appended.again).toBe(false);
    expect(same(appended)).toBe(true);
  });

  /** A deterministic 32-bit PRNG, so a failure can be replayed. */
  function rng(seed: number): () => number {
    let state = seed >>> 0;
    return () => {
      state = (state * 1664525 + 1013904223) >>> 0;
      return state / 0x100000000;
    };
  }

  it.each([
    [FANUC, ['O1000', '(ROUGH)', '(T5  D12 FLAT END MILL)', 'T1 M6', 'T5', 'G0 X0. Y0.', 'M1', '(T3 M6)', 'M06T4', 'G1 Z-1. F200. (CUT)', '', 'M30', 'M98 P1000', 'N50 (ROUGHING)', 'T0 M6']],
    [KLARTEXT, ['0 BEGIN PGM A MM', '1 * - ROUGH', '2 TOOL CALL 1 Z S100', '3 L X+1 R0 FMAX', '4 TOOL CALL 1 Z S200', '5 TOOL CALL 2 Z S300 ; D8 DRILL', '6 LBL 1', '7 CALL LBL 1', '8 STOP', '9 * - FINISH', '10 END PGM A MM', '11 BEGIN PGM B MM']],
  ])('%s: edits between the steps never change what the tree comes to (500 random rounds)', (profileId, pool) => {
    const cp = compiled(profileId);
    const random = rng(profileId === FANUC ? 20261020 : 20261021);
    for (let round = 0; round < 500; round++) {
      const lines: string[] = [];
      const count = 1 + Math.floor(random() * 25);
      for (let i = 0; i < count; i++) lines.push(pool[Math.floor(random() * pool.length)]);
      const outline = new OutlineIndex(cp);
      outline.reset([...lines]);
      const edits = Math.floor(random() * 4);
      for (let e = 0; e < edits; e++) {
        outline.aggregateSome(1 + Math.floor(random() * 6), 1 + Math.floor(random() * 3));
        const start = 1 + Math.floor(random() * lines.length);
        const removed = Math.floor(random() * 3);
        const endOld = Math.min(lines.length, start + removed - 1);
        const fresh: string[] = [];
        for (let i = Math.floor(random() * 3); i > 0; i--) fresh.push(pool[Math.floor(random() * pool.length)]);
        const removedCount = Math.max(0, endOld - start + 1);
        if (lines.length - removedCount + fresh.length === 0) continue;
        outline.applyChange(start, endOld, fresh);
        lines.splice(start - 1, removedCount, ...fresh);
      }
      finishInSteps(outline, 1 + Math.floor(random() * 4), 1 + Math.floor(random() * 3));
      const want = answer(index(lines.join('\n'), cp));
      if (answer(outline) !== want) throw new Error(`round ${round} differs\n${JSON.stringify(lines)}\n${answer(outline)}\n${want}`);
    }
  });
});

// A tool number gEdit cannot read is a tool change to an unknown tool: the row shows the word
// as written and names no tool, and nothing falls back to the tool before it.
describe('a tool number that is a variable', () => {
  const rows = (id: string, program: string[], cp = compiled(id)) =>
    index(program.join('\n'), cp)
      .items()
      .filter((item) => item.kind === 'tool')
      .map((item) => [item.line, item.text, item.tool]);

  it.each([
    ['Fanuc mill, on the change line', 'fanuc-gcode', ['T1 M6', 'T2', 'T#5 M6'], [[1, 'T1', '1'], [3, 'T#5', undefined]]],
    ['Fanuc mill, preselected', 'fanuc-gcode', ['T1 M6', 'T#5', 'M6', 'M6 T[#1+1]'], [[1, 'T1', '1'], [3, 'T#5', undefined], [4, 'T[#1+1]', undefined]]],
    ['Fanuc lathe', 'fanuc-lathe', ['T0101', 'T#5'], [[1, 'T1', '01'], [2, 'T#5', undefined]]],
    ['Okuma', 'okuma-osp', ['T010101', 'T=V5'], [[1, 'T1', '01'], [2, 'T=V5', undefined]]],
    ['Okuma, a tool group and a variable', 'okuma-osp', ['T0101', 'TDG=010012 M423', 'TL=V5', 'TG=05 OG=1'], [[1, 'T1', '01'], [2, 'TDG=010012', undefined], [3, 'TL=V5', undefined], [4, 'TG=05', undefined]]],
    ['Sinumerik mill', 'sinumerik-mill', ['T1 M6', 'T2', 'T=R5 M6', 'T="ROUGH_"<<R1 M6'], [[1, 'T1', '1'], [3, 'T=R5', undefined], [4, 'T="ROUGH_"<<R1', undefined]]],
    ['Sinumerik turning', 'sinumerik', ['T1', 'T=R5', 'T1=R6'], [[1, 'T1', '1'], [2, 'T=R5', undefined], [3, 'T1=R6', undefined]]],
    ['Klartext', 'heidenhain-klartext', ['1 TOOL CALL 1 Z S1000', '2 TOOL CALL Q5 Z S2000', '3 TOOL CALL S500', '4 TOOL CALL QL2'], [[1, 'T1', '1'], [2, 'TOOL CALL Q5', undefined], [4, 'TOOL CALL QL2', undefined]]],
  ])('%s', (_what, id, program, want) => {
    expect(rows(id, program)).toEqual(want);
  });

  it('does not name the tool before when the tool pattern cannot read the number', () => {
    const narrow = variant(FANUC, (p) => {
      p.toolCall.tool = '(?<![A-Z])T(?<tool>\\d{1,4})(?!\\d)';
    });
    expect(rows(FANUC, ['T1 M6', 'T12345', 'M6'], narrow)).toEqual([
      [1, 'T1', '1'],
      [3, 'T12345', undefined],
    ]);
  });

  it('leaves a T that is only a comment, and a preselected number, as they were', () => {
    expect(rows(FANUC, ['T1 M6', 'M6 (WAS T#5)', 'T#5', 'T3', 'M6'])).toEqual([
      [1, 'T1', '1'],
      [2, 'T1 — WAS T#5', '1'],
      [5, 'T3', '3'],
    ]);
  });
});

// 5b-12, 5b-06: the words of a macro call are variables of the macro (Fanuc `T` is #20).
describe('the T of a macro call', () => {
  const rows = (id: string, program: string[]) => {
    const { cp, db } = viewOf(id);
    const outline = new OutlineIndex(cp, macroLinesOf(db));
    outline.reset(program);
    return outline.items().map((item) => `${item.kind} ${item.text}@${item.line}`).filter((row) => row.startsWith('tool '));
  };

  it.each(['fanuc-gcode', 'haas', 'brother', 'mazak'])('%s: is not the tool of the next M6, nor a tool of its own', (id) => {
    expect(rows(id, ['T1 M6', 'G65 P9010 T5', 'M6', 'G65 P9010 T7 M6', 'G066P9010T6', 'G67', 'M6'])).toEqual(['tool T1@1', 'tool T1@3', 'tool T1@7']);
  });

  it.each(['fanuc-lathe', 'mazak-t'])('%s: is no tool call', (id) => {
    const second = id === 'mazak-t' ? 'T002T000 M6' : 'T0202';
    expect(rows(id, ['G65 P9010 T0303', second])).toHaveLength(1);
  });

  it.each(['fanuc-gcode', 'haas', 'mazak'])('%s: is an argument in every block between G66.1 and G67', (id) => {
    expect(rows(id, ['T1 M6', 'G66.1 P9010 T9', 'X1. T5', 'T6 M6', 'G67', 'M6'])).toEqual(['tool T1@1', 'tool T1@6']);
    // G66 runs its macro behind the moves only: its blocks are blocks of the program.
    expect(rows(id, ['T1 M6', 'G66 P9010 T9', 'T6 M6', 'G67'])).toEqual(['tool T1@1', 'tool T6@3']);
    // The calls nest, each G67 ends the last one, and a new program starts without any.
    expect(rows(id, ['G66.1 P1', 'G66 P2', 'G67', 'T4 M6', 'G67', 'T5 M6'])).toEqual(['tool T5@6']);
    expect(rows(id, ['O1', 'G66.1 P1', 'M30', 'O2', 'T4 M6'])).toEqual(['tool T4@5']);
    // One line ends a call and begins the next one; the blocks of G66 around it are of the program.
    const next = ['T1 M6', 'G66.1 P1', 'X1', 'G67 G66.1 P2', 'X2 T8', 'G67', 'T2 M6', 'G1 X1', 'T3 M6'];
    expect(rows(id, next)).toEqual(['tool T1@1', 'tool T2@7', 'tool T3@9']);
    expect(rows(id, ['G66 P1', 'G66.1 P2', 'T4 M6', 'G67', 'T5 M6', 'G67'])).toEqual(['tool T5@5']);
    expect(rows(id, ['G66.1 P1', 'G66.1 P2', 'G67 T4 M6', 'G67', 'T5 M6'])).toEqual(['tool T5@5']);
  });

  it('reads the same after an edit as from the start', () => {
    const { cp, db } = viewOf('fanuc-gcode');
    const outline = new OutlineIndex(cp, macroLinesOf(db));
    outline.reset(['T1 M6', 'X1.', 'T6 M6']);
    outline.items();
    outline.applyChange(2, 2, ['G66.1 P1']);
    expect(outline.items().filter((item) => item.kind === 'tool').map((item) => item.line)).toEqual([1]);
  });

  it('keeps every T where the code data has no macro call', () => {
    expect(macroLinesOf(viewOf('heidenhain-klartext').db)).toBeNull();
    expect(macroLinesOf(viewOf('okuma-osp').db)?.read('T0101') ?? null).toBeNull();
  });
});

// T136: a machine switch (or a reload) only rebuilds the map when the profile it reads is
// another one. Which parts of a profile those are is what this pins.
describe('sameOutlineReading (T136)', () => {
  const fanuc = compiled(FANUC);

  it('is true for the same profile, and for an equal one that is another object', () => {
    expect(sameOutlineReading(fanuc, fanuc)).toBe(true);
    expect(sameOutlineReading(fanuc, variant(FANUC, () => {}))).toBe(true);
  });

  it('is true when only what the map does not read differs: the modal power-on state, the code database, the names', () => {
    const other = variant(FANUC, (p) => {
      p.modal = { ...p.modal, initial: { ...p.modal?.initial, units: 'G20' }, units: 'inch', diameter: 'on' };
      p.codes = 'something-else';
      p.name = 'Another name';
      p.shortName = 'Other';
      p.version += 1;
    });
    expect(sameOutlineReading(fanuc, other)).toBe(true);
  });

  it.each([
    ['an outline rule', (p: Profile) => { p.outline = p.outline.filter((rule) => rule.kind !== 'comment'); }],
    ['the tool-call trigger', (p: Profile) => { p.toolCall.trigger = 'M0*6(?!\\d)|M0*60'; }],
    ['the tool word', (p: Profile) => { p.toolCall.tool = 'T(?<tool>\\d{1,4})'; }],
    ['the next tool of a change', (p: Profile) => { p.toolCall.next = 'L(?<tool>\\d+)'; }],
    ['the tool address', (p: Profile) => { p.addresses = { ...p.addresses, tool: 'Q' }; }],
    ['where the tool is taken from', (p: Profile) => { p.toolCall.toolFrom = p.toolCall.toolFrom === 'same-line' ? 'same-line-or-last' : 'same-line'; }],
    ['the tool list settings', (p: Profile) => { p.toolList = { ...p.toolList, dropLeadingZeros: !(p.toolList?.dropLeadingZeros === true) } as Profile['toolList']; }],
    ['the comment markers', (p: Profile) => { p.syntax.comments = [...p.syntax.comments, { start: ';', end: null }]; }],
    ['the case rule', (p: Profile) => { p.syntax.caseSensitive = true; }],
  ])('is false when %s differs', (_what, patch) => {
    expect(sameOutlineReading(fanuc, variant(FANUC, patch))).toBe(false);
  });
});

// 5d-54: the ISO part of a Sinumerik program is one row; nothing in it is a tool, a call or a label.
describe('lines the map does not read', () => {
  const cp = compiled('sinumerik-mill');
  const LINES = ['T="A" M6', 'MSG("ONE")', 'G291', 'T5 M6 (DRILL 5)', 'M98 P2 L3', 'M1', 'G290', 'M6', 'T="B" M6', 'M30'];
  const part = { first: 3, last: 6, text: 'ISO' };
  const read = (lines: string[], unread: () => { first: number; last: number; text: string }[], step?: number): OutlineIndex => {
    const outline = new OutlineIndex(cp, null, unread);
    outline.reset(lines);
    if (step !== undefined) while (!outline.aggregateSome(step, step));
    return outline;
  };

  it('shows them as one row, closes the tool above and knows no tool below', () => {
    const outline = read(LINES, () => [part]);
    const items = outline.items();
    expect(items.map(({ kind, line, endLine }) => [kind, line, endLine])).toEqual([
      ['tool', 1, 2],
      ['section', 3, 6],
      ['tool', 8, 8],
      ['tool', 9, 10],
    ]);
    expect(items[1].text).toBe('ISO');
    expect(items[2].tool).toBeUndefined();
    expect(outline.toolLines()).toEqual([1, 8, 9]);
    // Without the part, its tool and its call are rows.
    expect(index(LINES.join('\n'), cp).toolLines()).toContain(4);
  });

  it('gives the same tree in steps, and reads the lines again when the part changes', () => {
    for (const step of [1, 2, 3, 5]) expect(read(LINES, () => [part], step).items(), `${step}`).toEqual(read(LINES, () => [part]).items());
    let parts = [part];
    const outline = read(LINES, () => parts);
    outline.items();
    parts = [];
    outline.applyChange(3, 3, ['']);
    expect(outline.items()).toEqual(index([...LINES.slice(0, 2), '', ...LINES.slice(3)].join('\n'), cp).items());
  });

  it('takes no description out of the part', () => {
    const outline = read(['G291', '(FROM ISO)', 'G290', 'T="B" M6'], () => [{ first: 1, last: 2, text: 'ISO' }]);
    expect(outline.items()[1].text).not.toContain('FROM ISO');
  });
});
