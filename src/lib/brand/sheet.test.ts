// What the style sheet `src/app.css` compiles to. It takes Tailwind's theme and base reset
// and none of its utilities (5f-12): a utility rule is a single-class selector, so
// `.contents`, `.invisible` or `.shadow` also matched Monaco's own DOM and changed it.

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { compile } from 'tailwindcss';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '../..');
const require = createRequire(import.meta.url);

/** The sheet as Tailwind builds it when the sources hold every one of `words`. */
async function build(words: string[]): Promise<string> {
  const compiler = await compile(readFileSync(join(SRC, 'app.css'), 'utf8'), {
    base: SRC,
    loadStylesheet: async (id) => {
      const path = require.resolve(id === 'tailwindcss' ? 'tailwindcss/index.css' : id);
      return { path, base: dirname(path), content: readFileSync(path, 'utf8') };
    },
  });
  return compiler.build(words).replace(/\/\*[\s\S]*?\*\//g, '');
}

describe('app.css', () => {
  it('writes no utility class for a word the sources hold', async () => {
    // Words Monaco uses as class names too.
    const words = ['contents', 'end', 'fixed', 'hidden', 'inline', 'invisible', 'italic', 'shadow', 'start', 'visible'];
    const out = await build(words);
    for (const word of words) expect(out, word).not.toMatch(new RegExp(`\\.${word}(?![\\w-])`));
  });

  it('keeps the base reset and the font smoothing', async () => {
    const out = await build([]);
    expect(out).toContain('box-sizing: border-box');
    expect(out).toContain('-webkit-font-smoothing: antialiased');
    expect(out).toContain('-moz-osx-font-smoothing: grayscale');
  });
});
