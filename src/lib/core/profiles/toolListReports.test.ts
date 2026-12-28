// The programs the Tool List once got wrong without saying so (`tests/fixtures/tool-list/cases.json`),
// read by the program map and the modal state of the app. The command's rows and findings are held to
// the same file by `src-tauri/crates/gedit-nc/tests/tool_list_reports.rs`.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { macroLinesOf } from '$lib/core/codes/macroCalls';
import { ModalInterpreter } from '$lib/core/nc/modal';
import { maskComments } from '$lib/core/nc/mask';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import type { Profile } from './types';
import { BUILTIN_PROFILE_JSON, BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import { viewOf } from '../../../../tests/unit/helpers/inspectView';
import { OutlineIndex } from './outline';

interface Case {
  fault: string;
  profile: string;
  lines: string[];
  rows: string[];
  map?: string[];
  speed?: string | null;
}

const CASES = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/tool-list/cases.json', import.meta.url)), 'utf8')) as Case[];

describe('the programs of the Tool List cases', () => {
  it.each(CASES.map((c) => [`${c.profile}: ${c.lines.join(' | ')}`, c] as const))('%s', (_, c) => {
    const { cp, db } = viewOf(c.profile);
    const outline = new OutlineIndex(cp, macroLinesOf(db));
    outline.reset(c.lines);
    const tools = outline.items().filter((item) => item.kind === 'tool');
    const map = tools.map((item) => `${item.text.split(' — ')[0]}@${item.line}`);
    expect(map, c.fault).toEqual(c.map ?? c.rows.map((row) => row.split(' ')[0]));

    if (c.speed === undefined) return;
    const modal = new ModalInterpreter(cp, db);
    let state: LineState | undefined;
    c.lines.forEach((line, i) => {
      const read = tokenizeLine(line, cp, state);
      state = read.state;
      modal.update(read.tokens, i + 1, maskComments(line, cp));
    });
    expect(modal.state().speed?.valueText ?? null, c.fault).toBe(c.speed);
  });
});

describe('the blocks whose tool word nobody can read (`toolCall.unsettled`)', () => {
  const raws = BUILTIN_PROFILE_SOURCES.map((source) => source.raw as { id: string; extends?: string; machineType?: string; toolCall?: object });
  const resolved = new Map((BUILTIN_PROFILE_JSON as Profile[]).map((profile) => [profile.id, profile]));

  it('are those of three lathes', () => {
    const having = [...resolved.values()].filter((profile) => profile.toolCall.unsettled !== undefined);
    expect(having.map((profile) => [profile.id, profile.machineType])).toEqual([
      ['fanuc-lathe', 'lathe'],
      ['mazak-t', 'lathe'],
      ['okuma-osp', 'lathe'],
    ]);
  });

  it('5d-10: only the Okuma lathe has a word that puts the tool away', () => {
    expect([...resolved.values()].filter((profile) => profile.toolCall.putsAway !== undefined).map((profile) => profile.id)).toEqual(['okuma-osp']);
  });

  it('are never taken over from a parent of the other machine type', () => {
    for (const raw of raws) {
      const parent = raw.extends === undefined ? undefined : resolved.get(raw.extends);
      if (parent === undefined || parent.machineType === resolved.get(raw.id)?.machineType) continue;
      // The codes of a lathe mean something else on a machining centre, so the child says it itself.
      for (const member of ['ignore', 'unsettled'] as const) {
        if (parent.toolCall[member] !== undefined) expect(Object.keys(raw.toolCall ?? {}), `${raw.id} ${member}`).toContain(member);
      }
    }
  });
});
