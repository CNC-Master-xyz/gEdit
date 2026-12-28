// Words that are an angle or a factor although their address is an axis (5b-18): `ROT Z45`, `SCALE X2`
// of Sinumerik, the second axis under `G16` of Fanuc. The inspector, the hover and the calculator's tape
// say the same. No code of the code data says it: the table is `calculator/wordKinds.ts`.

import { describe, expect, it } from 'vitest';
import { t } from '$lib/i18n';
import { inspectBlock, type InspectView } from '$lib/core/codes/inspect';
import { ModalIndex } from '$lib/core/nc/modal';
import { rewriteWord } from '$lib/core/nc/rewriteWord';
import { reads } from '../../../../tests/unit/helpers/calculatorProgram';
import { preset, viewOf } from '../../../../tests/unit/helpers/inspectView';
import { hoverAt } from './hoverText';

const fanuc = (id: string): InspectView => viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', id) } });

function row(view: InspectView, text: string, written: string) {
  const lines = text.split('\n');
  const index = new ModalIndex(view.cp, view.db);
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1_000)) {
    // until the whole text is read
  }
  const after = index.stateAfter(lines.length);
  const found = inspectBlock({ line: lines.length, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' }, view, null, after).words.find((w) => w.written === written);
  if (!found) throw new Error(`no row ${written}`);
  return { ...found, after, line: lines[lines.length - 1] };
}

const shown = (view: InspectView, text: string, written: string): string => {
  const { value } = row(view, text, written);
  return `${value?.effective ?? '-'} ${value?.unit ?? '-'}`;
};

describe('an axis word that is no length', () => {
  it.each(['sinumerik', 'sinumerik-mill'])('%s: the words of a rotation are angles, those of a scaling factors', (profile) => {
    const view = viewOf(profile);
    for (const [text, written, expected] of [
      ['ROT Z45', 'Z45', '45 deg'],
      ['AROT X30', 'X30', '30 deg'],
      ['ROTS X10 Y20', 'Y20', '20 deg'],
      ['SCALE X2', 'X2', '- -'],
      ['ASCALE X2 Y0.5', 'Y0.5', '- -'],
      // A shift stays a length.
      ['TRANS X10', 'X10', '10 mm'],
      ['ROT Z45\nG1 Z45', 'Z45', '45 mm'],
    ]) {
      expect(shown(view, text, written), text).toBe(expected);
    }
    // Neither is a diameter, on a lathe either.
    for (const text of ['AROT X30', 'SCALE X30']) expect(row(view, text, 'X30').notes.map((n) => n.key)).toEqual(['inspector.note.axisData']);
    expect(reads(profile, 'ROT Z45')).toEqual(['Z45 = 45 deg']);
    expect(reads(profile, 'SCALE X2')).toEqual(['X2 = 2']);
  });

  it('Fanuc: the second axis under G16 is the angle, in every plane, until G15', () => {
    for (const view of [fanuc('calculator'), fanuc('is-b')]) {
      expect(shown(view, 'G17 G16\nG1 X50. Y45.', 'Y45.')).toBe('45 deg');
      expect(shown(view, 'G17 G16\nG1 X50. Y45.', 'X50.')).toBe('50 mm');
      expect(shown(view, 'G18 G16\nG1 Z50. X45.', 'X45.')).toBe('45 deg');
      expect(shown(view, 'G17 G16\nG81 X50. Y45. Z-5. R2. F100.', 'Y45.')).toBe('45 deg');
      expect(shown(view, 'G17 G16\nG15\nG1 X50. Y45.', 'Y45.')).toBe('45 mm');
      expect(shown(view, 'G68 X0 Y0 R45.', 'R45.')).toBe('45 deg');
      for (const written of ['P2.', 'I2.']) expect(shown(view, `G51 X0 Y0 ${written}`, written)).toBe('- -');
    }
    // The steps of an angle on a machine that counts them, and back.
    const isB = fanuc('is-b');
    const word = row(isB, 'G17 G16\nG1 X50. Y45000', 'Y45000');
    expect(shown(isB, 'G17 G16\nG1 X50. Y45000', 'Y45000')).toBe('45 deg');
    expect(rewriteWord(word.line, word.token, '30', word.how!)).toMatchObject({ ok: true, line: 'G1 X50. Y30000' });
  });

  it('is said by the hover too, where the value depends on the machine', () => {
    const view = fanuc('is-b');
    const { line, after } = row(view, 'G17 G16\nG1 X50. Y45000', 'Y45000');
    const markdown = hoverAt(line, line.indexOf('Y45000'), view.cp, view.db, t, undefined, { context: { before: null, after, profile: view.profile, machine: view.machine } })?.markdown;
    expect(markdown).toContain('45 deg');
    expect(markdown).not.toContain('45 mm');
  });
});

describe('the state of a Fagor program', () => {
  it('shows no scale once #SCALE [1] or G72 S1 has ended it', () => {
    const view = viewOf('fagor-8065');
    for (const text of ['#SCALE [2]\n#SCALE [1]', 'G72 S2\nG72 S1']) {
      const lines = text.split('\n');
      const index = new ModalIndex(view.cp, view.db);
      index.reset(2, (n) => lines[n - 1] ?? '');
      while (!index.buildSome(1_000)) {
        // until the whole text is read
      }
      const { state } = inspectBlock({ line: 2, lineCount: 2, getLine: (n) => lines[n - 1] ?? '' }, view, index.stateAfter(1), index.stateAfter(2));
      expect(state.map((r) => r.value).filter((v) => /SCALE|G72/.test(v))).toEqual([]);
    }
  });
});
