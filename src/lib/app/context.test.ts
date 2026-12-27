// `ctx` is what the runtime harness drives the app through (plan §7.9), so it has to keep
// every service the milestone promises. Importing it here also runs the whole singleton
// graph in node, which is the guard that keeps Monaco and the Tauri runtime out of module
// scope: `monaco/editorService.ts` must load `$lib/monaco/core` dynamically, or this test
// fails.

import { describe, expect, it } from 'vitest';
import { ctx } from './context';

/** Every field of `AppContext` at M1 (plan §7.2). Later preludes extend this list. */
const M1_SERVICES = [
  'commands',
  'ribbon',
  'panels',
  'statusItems',
  'docs',
  'editor',
  'files',
  'dialogs',
  'modals',
  'status',
  'layout',
  'profiles',
  't',
] as const;

/** What P2 adds (plan §7.3). */
const M2_SERVICES = ['settings', 'uiState', 'recent', 'external', 'compare'] as const;

/** What P3 adds (plan §7.3). */
const M3_SERVICES = ['codes', 'outline'] as const;

/** What P4 adds (plan §7.3). */
const M4_SERVICES = ['transforms', 'results', 'bookmarks'] as const;

/** What P5 adds (plan §7.3). */
const M5_SERVICES = ['scripts'] as const;

/** What P6 adds (plan §7.15). */
const M6_SERVICES = ['machines'] as const;

/** What P7 adds (plan §7.9). */
const M7_SERVICES = ['fileMemory', 'session', 'recovery'] as const;

/** What P12 adds (plan §7.17). */
const M12_SERVICES = ['channels'] as const;

/** What P13 adds (plan §7.3, §7.12). */
const M13_SERVICES = ['userConfig'] as const;

/** What Phase 3 (P3a) adds (Phase 3 plan §6.2). */
const P3A_SERVICES = ['modal'] as const;

/** What P3b adds (Phase 3 plan §6.11). */
const P3B_SERVICES = ['templates'] as const;

/** What P4e adds (Phase 4 plan §6.7; the prelude wires the stub, P4.22b implements it). */
const P4E_SERVICES = ['channelPanes'] as const;

/** What P4c adds (Phase 4 plan §6.5 rule 10; the prelude wires the stub, P4.15 implements it). */
const P4C_SERVICES = ['print'] as const;

/** What P4g adds (Phase 4 plan §6.9 rule 46: the harness reaches them through `h.app.ctx`). */
const P4G_SERVICES = ['userKeys', 'packages'] as const;

/** What step 1 of the calculator adds (docs/planning/calculator.md, "Build plan of step 1"). */
const CALCULATOR_SERVICES = ['pages', 'calculator', 'calculatorCards', 'calculatorLink', 'calculatorContext', 'materials'] as const;

const SERVICES = [
  ...M1_SERVICES,
  ...M2_SERVICES,
  ...M3_SERVICES,
  ...M4_SERVICES,
  ...M5_SERVICES,
  ...M6_SERVICES,
  ...M7_SERVICES,
  ...M12_SERVICES,
  ...M13_SERVICES,
  ...P3A_SERVICES,
  ...P3B_SERVICES,
  ...P4E_SERVICES,
  ...P4C_SERVICES,
  ...P4G_SERVICES,
  ...CALCULATOR_SERVICES,
];

describe('app context', () => {
  it('exposes every M1 to M7, M12, M13, P3a, P3b, P4e, P4c, P4g and calculator service', () => {
    expect(Object.keys(ctx).sort()).toEqual([...SERVICES].sort());
  });

  it('holds real singletons, not placeholders', () => {
    for (const name of SERVICES) {
      expect(ctx[name], name).toBeTruthy();
    }
    expect(typeof ctx.t).toBe('function');
    expect(ctx.t('common.cancel')).toBe('Cancel');
  });
});
