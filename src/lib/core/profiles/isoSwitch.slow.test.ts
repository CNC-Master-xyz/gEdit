// 5d-54: the ISO parts are found again for the first hover, completion and map after an edit
// (`monaco/isoParts.ts`), so the look at a large program has a budget. The rules are in `isoSwitch.test.ts`.

import { describe, it } from 'vitest';
import type { CodeDb } from '$lib/core/codes/types';
import sinumerikCodes from '$lib/data/codes/sinumerik.json';
import { expectWithin } from '../../../../tests/unit/helpers/budget';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { isoParts } from './isoSwitch';

describe('budget', () => {
  const cp = cpOf('sinumerik-mill');
  const codes = sinumerikCodes as unknown as CodeDb;
  const body = Array.from({ length: 300_000 }, (_, i) => `N${i} G1 X${(i % 977) / 10} Y${(i % 89) / 7} F500 ; ROUGH`);
  const run = (lines: string[], ms: number, what: string): void => {
    isoParts(lines, cp, codes);
    const started = performance.now();
    isoParts(lines, cp, codes);
    const took = performance.now() - started;
    expectWithin(took, ms, `${what}: ${took.toFixed(0)} ms`);
  };

  it('looks through 300,000 lines without a switch, and with one at the start', () => {
    const plain = body.map((line) => line.replace(/29[01]/g, '288'));
    run(plain, 60, '300,000 lines without a switch');
    run(['G290', ...plain], 250, '300,000 lines behind a G290');
    run(['G291', ...plain.slice(1), 'G290'], 250, '300,000 lines in an ISO part');
  });
});
