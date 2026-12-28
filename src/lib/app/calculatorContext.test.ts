// What the calculator knows of the program at the cursor. The program lines were written for this test.

import { get } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import type { CalculatorContext } from '$lib/core/calculator/types';
import { calculatorRig, type RigOptions } from '../../../tests/unit/helpers/calculatorRig';
import { preset } from '../../../tests/unit/helpers/inspectView';
import { createCalculatorContext, limitValues } from './calculatorContext';

function at(line: number, o: RigOptions) {
  const rig = calculatorRig(o);
  rig.moveTo(line);
  return createCalculatorContext(rig.contextDeps()).now();
}
const read = (c: CalculatorContext) => Object.fromEntries(Object.entries(c.state.values).map(([k, v]) => [k, v.value]));
const reasons = (c: CalculatorContext) => c.state.issues.map((i) => i.reason);

const MILL = 'G21 G90 G94\nT3 M6\nG97 S3000 M3\nG1 X50. F200\nM30';

describe('the state at the cursor', () => {
  it('has the speed in rev/min, the feed and the tool', () => {
    const c = at(4, { text: MILL });
    expect(read(c)).toEqual({ speed: '3000', 'feed-per-min': '200' });
    expect(c.state.values.speed).toEqual({ value: '3000', written: 'S3000', line: 3 });
    expect(c.state.tool).toBe('3');
    expect(c.units).toMatchObject({ value: 'mm', assumed: false });
  });

  it('is that of the line: nothing is known before it is written', () => {
    expect(read(at(1, { text: MILL }))).toEqual({});
  });

  it('has a cutting speed under constant surface speed, and no speed in rev/min', () => {
    const c = at(3, { profile: 'fanuc-lathe', text: 'G21 G99\nG96 S180 M3\nG1 X50. F0.25', params: { numberInput: preset('fanuc-lathe', 'calculator') } });
    expect(read(c)).toEqual({ 'surface-speed': '180', 'feed-per-rev': '0.25' });
  });

  it('drops a number whose mode has changed since', () => {
    const c = at(3, { profile: 'fanuc-lathe', text: 'G21 G98 G97 S1500 M3\nG1 X50. F200.\nG96 G99', params: { numberInput: preset('fanuc-lathe', 'calculator') } });
    expect(read(c)).toEqual({});
    expect(reasons(c)).toEqual(['wrongMode', 'wrongMode']);
  });

  it('does not take the feed of a tap for a cutting feed', () => {
    const c = at(2, { text: 'G21 G90 G94 G97 S500 M3\nG84 X10. Y10. Z-15. R2. F625.' });
    expect(read(c)).toEqual({ speed: '500' });
    expect(reasons(c)).toEqual(['wrongMode']);
  });

  it('does not take the pitch at a hole of a Fagor G84, nor the feed of a hole pattern (5b-17)', () => {
    const fagor = (line: number, text: string) => at(line, { profile: 'fagor-8065', text });
    const tap = 'G95 S500 M3 F0.2\nG84 Z2 I-12\nX10 F1.5\nG80';
    expect(read(fagor(1, tap))).toMatchObject({ 'feed-per-rev': '0.2' });
    expect(read(fagor(3, tap))['feed-per-rev']).toBeUndefined();
    expect(reasons(fagor(3, tap))).toContain('wrongMode');
    // Behind a drill the same word is its feed.
    expect(read(fagor(3, tap.replace('G84', 'G81')))['feed-per-rev']).toBe('1.5');
    const pattern = 'G95 S500 M3 F0.2\nG81 Z2 I-12\nG160 X50 I10 F2\nX80';
    expect(read(fagor(4, pattern))['feed-per-rev']).toBe('0.2');
  });

  it('has no speed after a Klartext cutting speed, and the old feed after M103 (5b-22, 5b-41)', () => {
    const klartext = (line: string) => at(2, { profile: 'heidenhain-klartext', text: `TOOL CALL 1 Z S3000 F400\n${line}` });
    expect(read(klartext('FUNCTION TURNDATA SPIN VCONST:ON VC:120'))).toEqual({ 'feed-per-min': '400' });
    expect(read(klartext('L X+5 M103 F20'))).toEqual({ speed: '3000', 'feed-per-min': '400' });
  });

  it('does not take the angle beside M19 for a speed (5b-16)', () => {
    expect(read(at(2, { text: 'G21 G90 G94 G97 S800 M3\nM19 S90' }))).toEqual({ speed: '800' });
  });

  it('goes on refusing a feed where a Sinumerik G70 leaves F and the positions in different units', () => {
    // As before 5b-15; the units the feed is read in are proven in `feedInch.test.ts`.
    const sinumerik = (text: string) => at(2, { profile: 'sinumerik-mill', text });
    expect(read(sinumerik('G90 G94 F500\nG71 X1'))).toEqual({ 'feed-per-min': '500' });
    expect(read(sinumerik('G90 G94 F500\nG70 X1'))).toEqual({});
    expect(read(sinumerik('G90 G94\nG70 X1 F500'))).toEqual({});
    expect(read(sinumerik('G90 G94\nG700 X1 F20'))).toEqual({ 'feed-per-min': '20' });
  });

  it('has the feed of a Heidenhain inch program in inch per minute, not in tenths', () => {
    const klartext = (line: string) => at(3, { profile: 'heidenhain-klartext', text: `BEGIN PGM A INCH\nTOOL CALL 1 Z S3000 F400\n${line}` });
    expect(read(klartext('L X+1'))).toMatchObject({ speed: '3000', 'feed-per-min': '40' });
    expect(read(klartext('L X+1 F100'))['feed-per-min']).toBe('10');
    expect(reasons(klartext('L A+90 F100'))).toEqual(['inchFeed']);
  });

  it('says a variable, and a feed that is stored on the machine', () => {
    expect(reasons(at(2, { text: 'G94 G97 S#101 M3\nG1 X1. F#102' }))).toEqual(['variable', 'variable']);
    const okuma = { profile: 'okuma-osp-mill', params: { numberInput: preset('okuma-osp-mill', 'okuma-1mm') } };
    expect(reasons(at(1, { ...okuma, text: 'G94 G1 X1 F5' }))).toEqual(['storedFeed']);
  });

  it('does not take the arguments of a macro call for a speed and a feed', () => {
    const c = at(3, { text: 'G21 G90 G94 S800\nG65 P9010 S5 F3.\nX5.' });
    // The S800 above the call is still the speed; no feed was written.
    expect(read(c)).toEqual({ speed: '800' });
    expect(reasons(c)).toEqual([]);
  });

  it('says so when the block of the feed is too long to be read', () => {
    const c = at(2, { text: `G21 G90 G94 G1 F200 (${'-'.repeat(4000)})\nX5.` });
    expect(read(c)).toEqual({});
    expect(reasons(c)).toEqual(['blockTooLong']);
  });

  it('is not ready while the state is being worked out', () => {
    const rig = calculatorRig({ text: MILL });
    rig.ready = false;
    const c = createCalculatorContext(rig.contextDeps()).now();
    expect(c).toMatchObject({ isProgram: true, units: null, state: { ready: false } });
  });
});

describe('the document and the machine', () => {
  it('marks units nobody wrote as assumed', () => {
    expect(at(1, { text: 'G1 X1.' }).units).toMatchObject({ value: 'mm', assumed: true });
    expect(at(1, { text: 'G20' }).units).toMatchObject({ value: 'inch', assumed: false });
  });

  it('has no state for a document that is no program', () => {
    expect(at(1, { text: '{}', path: '/tmp/profile.json' })).toMatchObject({ docId: 'd1', isProgram: false, units: null, machine: null });
  });

  it('gives the limits the machine has, and nothing for the others', () => {
    expect(at(1, { text: 'M30', params: {}, limits: { spindle: { main: 12000 } } })).toMatchObject({
      machine: { id: 'm', name: 'Mill 1' },
      limits: { 'spindle-speed': '12000' },
    });
    expect(limitValues({ spindle: { main: 8000, S2: 100 }, spindlePower: 18.5, spindleTorque: 120, efficiency: 87.5 })).toEqual({
      'spindle-speed': '8000', 'spindle-power': '18.5', 'spindle-torque': '120', efficiency: '0.875',
    });
    expect(limitValues({ efficiency: 100 })).toEqual({ efficiency: '1' });
    expect(limitValues({ efficiency: 5 })).toEqual({ efficiency: '0.05' });
    expect(limitValues(undefined)).toEqual({});
    expect(limitValues({ spindle: { S2: 100 }, spindlePower: 0 })).toEqual({});
  });
});

describe('following the cursor', () => {
  it('follows it once per frame while someone subscribes, and stops with the last one', () => {
    const rig = calculatorRig({ text: MILL });
    const { context } = createCalculatorContext(rig.contextDeps());
    expect(rig.listeners.cursors.size).toBe(0);
    const seen: (string | undefined)[] = [];
    const stop = context.subscribe((c) => seen.push(c.state.values.speed?.value));
    rig.moveTo(3);
    rig.moveTo(4);
    expect(rig.frames).toHaveLength(1);
    rig.flush();
    expect(seen).toEqual([undefined, '3000']);
    stop();
    expect(rig.listeners.cursors.size).toBe(0);
    expect(get(context).docId).toBe('d1');
  });

  it('says nothing twice', () => {
    const rig = calculatorRig({ text: 'G21\nG1\nG1' });
    let count = 0;
    const stop = createCalculatorContext(rig.contextDeps()).context.subscribe(() => count++);
    rig.moveTo(2);
    rig.flush();
    rig.moveTo(3);
    rig.flush();
    expect(count).toBe(1);
    stop();
  });
});
