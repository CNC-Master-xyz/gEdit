// From `G297` to `G296` an `S` on the Okuma machining centre is a position of the spindle and
// no speed (OSP-P200M programming manual, G code table, page 277; `sets.spindleWord`): the
// modal reader keeps the speed in force, and the inspector and the hover say what the word is.

import { describe, expect, it } from 'vitest';
import { hasKey, t } from '$lib/i18n';
import { escapeMarkdown, hoverAt } from './hoverText';
import { inspectBlock, type BlockInspection, type InspectInput } from './inspect';
import { ModalIndex } from '$lib/core/nc/modal';
import { viewOf } from '../../../../tests/unit/helpers/inspectView';

const view = viewOf('okuma-osp-mill');

const PROGRAM = ['G15 H1', 'G0 X0 S1000 M3', 'G297', 'S90', 'G0 X10', 'G296', 'S500'];

function read(line: number): { inspection: BlockInspection; input: InspectInput; index: ModalIndex } {
  const index = new ModalIndex(view.cp, view.db);
  index.reset(PROGRAM.length, (n) => PROGRAM[n - 1] ?? '');
  while (!index.buildSome(1_000)) {
    // until the whole text is read
  }
  const input: InspectInput = { line, lineCount: PROGRAM.length, getLine: (n) => PROGRAM[n - 1] ?? '' };
  return { index, input, inspection: inspectBlock(input, view, index.stateAfter(line - 1), index.stateAfter(line)) };
}

const rows = (inspection: BlockInspection): Record<string, string> =>
  Object.fromEntries(inspection.state.filter((r) => r.key === 'speed' || r.key === 'spindlePosition').map((r) => [r.key, r.value]));

describe('a spindle position on the Okuma machining centre', () => {
  it('leaves the speed in force and is shown as a position', () => {
    const { index } = read(4);
    expect(index.stateAfter(4)?.speed?.valueText).toBe('1000');
    expect(index.stateAfter(4)?.spindleAngle).toEqual({ code: 'G297', line: 3, position: '90' });
    expect(index.stateAfter(6)?.spindleAngle).toBeNull();
    expect(index.stateAfter(6)?.speed?.valueText).toBe('1000');
    expect(index.stateAfter(7)?.speed?.valueText).toBe('500');

    const { inspection } = read(4);
    expect(rows(inspection)).toEqual({ speed: 'S1000', spindlePosition: 'G297 S90' });
    const word = inspection.words.find((w) => w.written === 'S90')!;
    expect(word.notes.map((n) => n.key)).toEqual(['inspector.note.spindlePosition']);
    for (const msg of [...word.notes, ...inspection.state.map((s) => s.label)]) expect(hasKey(msg.key), msg.key).toBe(true);
    expect(rows(read(7).inspection)).toEqual({ speed: 'S500' });
  });

  it('says so in the hover', () => {
    const { index, input } = read(4);
    const line = PROGRAM[3];
    const markdown = hoverAt(line, 0, view.cp, view.db, t, undefined, {
      context: { before: index.stateAfter(3), after: index.stateAfter(4), profile: view.profile, machine: view.machine, blockLines: { first: 4, last: 4, line: 4, lineCount: PROGRAM.length, getLine: input.getLine } },
    })?.markdown;
    expect(markdown).toContain(escapeMarkdown(t('assistant.context.spindlePosition', { code: 'G297' })));
    expect(markdown).not.toContain('rpm');
  });
});
