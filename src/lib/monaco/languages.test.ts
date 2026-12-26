// Registering the dialects with Monaco (plan §5 WP3.4).
//
// Monaco itself never loads here — it needs a DOM, and importing it in node would also
// undo the rule that `$lib/monaco/core` is only ever reached through a dynamic import.
// The fake below records the three calls `registerAll` makes per profile plus the two
// `defineTheme` calls, which is the whole contract this module has with the editor.

import { describe, expect, it, vi } from 'vitest';
import { profiles as registry } from '$lib/stores/profiles';
import { defineThemes, languageConfiguration, previewRoleColors, registerAll, registerLanguages } from './languages';
import { THEME_IDS } from '$lib/core/grammar';
import { validateProfile } from '$lib/core/profiles/validate';
import { loadCodeDb } from '$lib/core/codes/load';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { ROLE_COLORS } from '$lib/core/grammar/roles';
import type { Monaco } from './setup';
import type { CodeDb } from '$lib/core/codes/types';
import type { Profile, ProfileColors } from '$lib/core/profiles/types';

interface Recorded {
  registered: { id: string; extensions?: string[]; aliases?: string[] }[];
  configured: [string, unknown][];
  grammars: [string, unknown][];
  themes: [string, unknown][];
}

/** A stand-in for the two Monaco namespaces this module touches. */
function fakeMonaco(): { monaco: Monaco; log: Recorded } {
  const log: Recorded = { registered: [], configured: [], grammars: [], themes: [] };
  const monaco = {
    languages: {
      register: (language: { id: string }) => log.registered.push(language),
      setLanguageConfiguration: (id: string, config: unknown) => log.configured.push([id, config]),
      setMonarchTokensProvider: (id: string, grammar: unknown) => log.grammars.push([id, grammar]),
    },
    editor: {
      defineTheme: (id: string, data: unknown) => log.themes.push([id, data]),
    },
  } as unknown as Monaco;
  return { monaco, log };
}

const profiles: Profile[] = BUILTIN_PROFILE_JSON.map((raw) => {
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  return checked.profile;
});
const dbOf = (profileId: string): CodeDb => {
  const profile = profiles.find((entry) => entry.id === profileId);
  return loadCodeDb(BUILTIN_CODE_DB_JSON[profile?.codes ?? '']);
};
const fanuc = profiles.find((p) => p.id === 'fanuc-gcode') as Profile;
const klartext = profiles.find((p) => p.id === 'heidenhain-klartext') as Profile;

describe('registerLanguages', () => {
  it('registers one language per profile, with its extensions and names', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, { list: () => profiles, codeDb: dbOf });

    expect(log.registered.map((entry) => entry.id)).toEqual(profiles.map((p) => p.id));
    const first = log.registered[0];
    // Monaco wants the leading dot; the profile stores the bare extension.
    expect(first.extensions).toEqual(fanuc.files.extensions.map((extension) => `.${extension}`));
    expect(first.aliases).toEqual(['Fanuc (ISO) mill', 'Fanuc']);
  });

  it('gives every language a configuration and a grammar, under the same id', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, { list: () => profiles, codeDb: dbOf });

    const ids = profiles.map((p) => p.id);
    expect(log.configured.map(([id]) => id)).toEqual(ids);
    expect(log.grammars.map(([id]) => id)).toEqual(ids);
    for (const [, grammar] of log.grammars) {
      const value = grammar as { defaultToken: string; tokenizer: { root: unknown[] } };
      expect(value.defaultToken).toBe('');
      expect(value.tokenizer.root.length).toBeGreaterThan(5);
    }
  });

  it('defines both generated themes as part of the registration', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, { list: () => profiles, codeDb: dbOf });
    expect(log.themes.map(([id]) => id).sort()).toEqual([THEME_IDS.dark, THEME_IDS.light].sort());
  });

  it('does nothing at all for an empty registry, without throwing', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, { list: () => [], codeDb: dbOf });
    expect(log.registered).toEqual([]);
    // The themes are still defined: `monaco/theme.ts` names them whatever happens, and an
    // id Monaco does not know falls back to `vs` without a word of warning.
    expect(log.themes).toHaveLength(2);
  });
});

describe('defineThemes', () => {
  it('hands Monaco a theme that inherits from a built-in base', () => {
    const { monaco, log } = fakeMonaco();
    defineThemes(monaco, profiles);
    const dark = log.themes.find(([id]) => id === THEME_IDS.dark)?.[1] as { base: string; inherit: boolean };
    expect(dark.base).toBe('vs-dark');
    expect(dark.inherit).toBe(true);
  });
});

describe('registerAll', () => {
  it('wires the real registry and the real code databases to Monaco', () => {
    const { monaco, log } = fakeMonaco();
    registerAll(monaco);
    expect(log.registered.map((entry) => entry.id)).toEqual([
      'fanuc-gcode',
      'haas',
      'mazak',
      'brother',
      'fanuc-lathe',
      'mazak-t',
      'heidenhain-klartext',
      'heidenhain-iso',
      'okuma-osp',
      'okuma-osp-mill',
      'sinumerik',
      'sinumerik-mill',
      'fagor-8065',
    ]);
    expect(log.grammars).toHaveLength(13);
    expect(log.themes).toHaveLength(2);
  });
});

describe('languageConfiguration', () => {
  it('reads the comment markers off the profile', () => {
    expect(languageConfiguration(fanuc).comments).toEqual({ blockComment: ['(', ')'] });
    expect(languageConfiguration(klartext).comments).toEqual({ lineComment: ';' });
  });

  it('leaves a comment delimiter out of the bracket pairs', () => {
    // `(` opens a comment in Fanuc, so bracket matching must not claim it.
    expect(languageConfiguration(fanuc).brackets).toEqual([['[', ']']]);
    expect(languageConfiguration(klartext).brackets).toEqual([
      ['[', ']'],
      ['(', ')'],
    ]);
  });

  it('still auto-closes a comment, and a Klartext string', () => {
    expect(languageConfiguration(fanuc).autoClosingPairs).toContainEqual({ open: '(', close: ')' });
    expect(languageConfiguration(klartext).autoClosingPairs).toContainEqual({ open: '"', close: '"' });
    expect(languageConfiguration(fanuc).autoClosingPairs).not.toContainEqual({ open: '"', close: '"' });
  });

  it('keeps an NC word in one piece', () => {
    const words = (p: Profile, text: string): string[] => text.match(languageConfiguration(p).wordPattern) ?? [];
    expect(words(fanuc, 'N10 G54.1 X10. F1500. #101')).toEqual(['N10', 'G54.1', 'X10.', 'F1500.', '#101']);
    // The sign is an operator, not part of the word.
    expect(words(fanuc, 'X-15.')).toEqual(['X', '15.']);
    expect(words(klartext, '5 TOOL CALL 1 Z S3000 Q200')).toEqual(['5', 'TOOL', 'CALL', '1', 'Z', 'S3000', 'Q200']);
    // Klartext writes its parameters with a letter sigil, so there is none to add.
    expect(languageConfiguration(klartext).wordPattern.source).not.toContain('#');
  });

  it('follows the decimal separator of the profile', () => {
    const comma = { ...fanuc, syntax: { ...fanuc.syntax, decimalSeparator: ',' } } as unknown as Profile;
    expect('X10,5'.match(languageConfiguration(comma).wordPattern)).toEqual(['X10,5']);
  });

  // B1: Klartext also writes the decimal comma (`syntax.decimalSeparatorAlt`), and a
  // double-click on `241,781` selected `241` or `781` instead of the number.
  it('keeps a number with the second decimal mark in one piece', () => {
    const words = (text: string): string[] => text.match(languageConfiguration(klartext).wordPattern) ?? [];
    expect(words('7 L X+241,781 Y-5.5 Z,5 FMAX')).toEqual(['7', 'L', 'X', '241,781', 'Y', '5.5', 'Z,5', 'FMAX']);
    expect(words('Q1 = 241,781')).toEqual(['Q1', '241,781']);
    // A comma with no digit behind it is no decimal mark.
    expect(words('Q1,Q2')).toEqual(['Q1', 'Q2']);
    // A profile without the second mark keeps a comma out of its numbers.
    expect('X10,5'.match(languageConfiguration(fanuc).wordPattern)).toEqual(['X10', '5']);
  });
});

// M13 (WP13.2, AD-29): a reload registers again, without registering an id twice.
describe('registering again after a reload', () => {
  const sources = (list: Profile[]) => ({ list: () => list, codeDb: (id: string) => dbOf(id === 'shop-lathe' ? fanuc.id : id) });

  it('registers an id once, however often it is called, and touches nothing that did not change', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, sources(profiles));
    const counts = { registered: log.registered.length, configured: log.configured.length, themes: log.themes.length };

    registerLanguages(monaco, sources(profiles));
    registerLanguages(monaco, sources(profiles.map((p) => structuredClone(p))));

    expect(log.registered).toHaveLength(counts.registered);
    expect(log.configured).toHaveLength(counts.configured);
    expect(log.grammars).toHaveLength(counts.configured);
    expect(log.themes).toHaveLength(counts.themes);
  });

  it('registers a new id and sets the grammar and the themes again', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, sources(profiles));
    const before = { registered: log.registered.length, themes: log.themes.length };
    const added = { ...structuredClone(fanuc), id: 'shop-lathe', name: 'Shop', shortName: 'Shop' };

    registerLanguages(monaco, sources([...profiles, added]));

    expect(log.registered).toHaveLength(before.registered + 1);
    expect(log.registered.at(-1)?.id).toBe('shop-lathe');
    expect(log.configured.filter(([id]) => id === 'shop-lathe')).toHaveLength(1);
    expect(log.grammars.filter(([id]) => id === 'shop-lathe')).toHaveLength(1);
    expect(log.themes).toHaveLength(before.themes + 2);
  });

  it('sets the configuration and grammar of a changed id again, and does not register it again', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, sources(profiles));
    const changed = structuredClone(fanuc);
    changed.syntax.comments = [{ start: ';', end: null }] as typeof changed.syntax.comments;

    registerLanguages(monaco, sources(profiles.map((p) => (p.id === fanuc.id ? changed : p))));

    expect(log.registered.filter((entry) => entry.id === fanuc.id)).toHaveLength(1);
    const configs = log.configured.filter(([id]) => id === fanuc.id);
    expect(configs).toHaveLength(2);
    expect((configs[1][1] as { comments: { lineComment?: string } }).comments.lineComment).toBe(';');
    expect(log.grammars.filter(([id]) => id === fanuc.id)).toHaveLength(2);
    // The ones that did not change were left alone.
    expect(log.configured.filter(([id]) => id === klartext.id)).toHaveLength(1);
  });

  it('follows profiles.revision when registerAll is used, and stops when disposed', () => {
    const { monaco, log } = fakeMonaco();
    const stop = registerAll(monaco);
    const initial = log.registered.length;
    expect(initial).toBe(registry.list().length);

    const user = { id: 'reload-demo', name: 'Demo', shortName: 'Demo', extends: 'fanuc-gcode' };
    try {
      expect(registry.reload([{ name: 'reload-demo.json', text: JSON.stringify(user) }])).toEqual([]);
      expect(log.registered).toHaveLength(initial + 1);
      expect(log.registered.at(-1)?.id).toBe('reload-demo');
      expect(log.themes.length).toBeGreaterThan(2);

      // A second reload of the same file registers nothing.
      registry.reload([{ name: 'reload-demo.json', text: JSON.stringify(user) }]);
      expect(log.registered).toHaveLength(initial + 1);

      stop();
      const other = { ...user, id: 'reload-demo-2' };
      registry.reload([{ name: 'reload-demo-2.json', text: JSON.stringify(other) }]);
      expect(log.registered).toHaveLength(initial + 1);
    } finally {
      stop();
      registry.reload([]);
    }
  });
});

// M13 review fix CODE-14b: one profile that cannot be registered does not take the others with it.
describe('a profile that cannot be registered', () => {
  it('is logged and skipped; the others are registered and the themes are defined', () => {
    const { monaco, log } = fakeMonaco();
    const broken = { ...structuredClone(fanuc), id: 'broken-one', name: 'Broken', shortName: 'Brk' };
    const errors: unknown[][] = [];
    const original = console.error;
    console.error = (...args: unknown[]) => void errors.push(args);
    try {
      registerLanguages(monaco, {
        list: () => [broken, ...profiles],
        codeDb: (id: string) => {
          if (id === 'broken-one') throw new Error('no code database');
          return dbOf(id);
        },
      });
    } finally {
      console.error = original;
    }
    expect(errors).toHaveLength(1);
    expect(String(errors[0][0])).toContain('broken-one');
    expect(log.registered.map((entry) => entry.id)).toEqual(profiles.map((p) => p.id));
    expect(log.themes.length).toBeGreaterThan(0);
  });

  it('registers an id once even when its grammar fails first and works on the retry', () => {
    const { monaco, log } = fakeMonaco();
    const original = console.error;
    console.error = () => undefined;
    let fail = true;
    const flaky = {
      ...monaco,
      languages: {
        ...monaco.languages,
        setMonarchTokensProvider: (id: string, grammar: unknown) => {
          if (fail && id === fanuc.id) throw new Error('grammar');
          log.grammars.push([id, grammar]);
        },
      },
    } as unknown as Monaco;
    try {
      const sources = { list: () => profiles, codeDb: dbOf };
      registerLanguages(flaky, sources);
      fail = false;
      registerLanguages(flaky, sources);
    } finally {
      console.error = original;
    }
    expect(log.registered.filter((entry) => entry.id === fanuc.id)).toHaveLength(1);
    expect(log.grammars.filter(([id]) => id === fanuc.id)).toHaveLength(1);
  });
});

// P4h (P4.41, plan §6.10 rule 6): the user's role colours reach the themes.
describe('the user role colours', () => {
  type Theme = { rules: { token: string; foreground?: string }[] };
  const feedOf = (log: Recorded, id: string, last = true): string | undefined => {
    const all = log.themes.filter(([themeId]) => themeId === id);
    const theme = (last ? all[all.length - 1] : all[0])?.[1] as Theme | undefined;
    return theme?.rules.find((rule) => rule.token === 'feed')?.foreground;
  };
  const sourcesWith = (palette: () => ProfileColors) => ({ list: () => profiles, codeDb: dbOf, roleColors: palette });

  it('defineThemes puts them in the place of the built-in colours', () => {
    const { monaco, log } = fakeMonaco();
    defineThemes(monaco, profiles, { dark: { feed: '#ffcc00' } });
    expect(feedOf(log, THEME_IDS.dark)).toBe('#ffcc00');
    expect(feedOf(log, THEME_IDS.light)).toBe(ROLE_COLORS.light.feed);
  });

  it('registerLanguages defines the themes with the colours of the source', () => {
    const { monaco, log } = fakeMonaco();
    registerLanguages(monaco, sourcesWith(() => ({ dark: { feed: '#ffcc00' } })));
    expect(feedOf(log, THEME_IDS.dark)).toBe('#ffcc00');
  });

  it('defines the themes again when the colours change, and only then', () => {
    const { monaco, log } = fakeMonaco();
    let palette: ProfileColors = {};
    const sources = sourcesWith(() => palette);
    registerLanguages(monaco, sources);
    expect(log.themes).toHaveLength(2);
    registerLanguages(monaco, sources);
    expect(log.themes).toHaveLength(2);
    palette = { dark: { feed: '#ffcc00' } };
    registerLanguages(monaco, sources);
    expect(log.themes).toHaveLength(4);
    expect(feedOf(log, THEME_IDS.dark)).toBe('#ffcc00');
    // languages were not registered or tokenized again for a colour change
    expect(log.registered).toHaveLength(profiles.length);
    expect(log.grammars).toHaveLength(profiles.length);
  });

  it('previewRoleColors shows a draft in the open editor and puts the saved colours back', () => {
    vi.useFakeTimers();
    try {
      const { monaco, log } = fakeMonaco();
      registerLanguages(monaco, sourcesWith(() => ({ dark: { feed: '#00ccff' } })));
      previewRoleColors({ dark: { feed: '#ffcc00' } });
      vi.advanceTimersByTime(20);
      expect(feedOf(log, THEME_IDS.dark)).toBe('#ffcc00');
      previewRoleColors(null);
      expect(feedOf(log, THEME_IDS.dark)).toBe('#00ccff');
    } finally {
      vi.useRealTimers();
    }
  });

  // CODE-4: a colour picker fires `input` tens of times a second; every definition repaints every editor.
  it('previewRoleColors defines the themes once per frame, with the newest draft (20 pushes, one pair)', () => {
    vi.useFakeTimers();
    try {
      const { monaco, log } = fakeMonaco();
      registerLanguages(monaco, sourcesWith(() => ({})));
      const before = log.themes.length;
      for (let i = 0; i < 20; i++) previewRoleColors({ dark: { feed: `#ffcc${(i + 10).toString(16).padStart(2, '0')}` } });
      expect(log.themes).toHaveLength(before);
      vi.advanceTimersByTime(20);
      expect(log.themes).toHaveLength(before + 2);
      expect(feedOf(log, THEME_IDS.dark)).toBe('#ffcc1d');
      vi.advanceTimersByTime(100);
      expect(log.themes).toHaveLength(before + 2);
      previewRoleColors(null);
    } finally {
      vi.useRealTimers();
    }
  });

  it('previewRoleColors(null) puts the saved colours back at once and drops a draft that was waiting', () => {
    vi.useFakeTimers();
    try {
      const { monaco, log } = fakeMonaco();
      registerLanguages(monaco, sourcesWith(() => ({ dark: { feed: '#00ccff' } })));
      const before = log.themes.length;
      previewRoleColors({ dark: { feed: '#ffcc00' } });
      expect(log.themes).toHaveLength(before);
      previewRoleColors(null);
      expect(feedOf(log, THEME_IDS.dark)).toBe('#00ccff');
      const after = log.themes.length;
      vi.advanceTimersByTime(100);
      expect(log.themes).toHaveLength(after);
    } finally {
      vi.useRealTimers();
    }
  });
});
