// A form that went away with its tab is not asked about. The teardown runs when a component is
// unmounted, which needs a DOM these tests do not have: the pages' wiring is read from their source.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { offerDraft } from './draftHook';

const source = (name: string): string => readFileSync(fileURLToPath(new URL(`./${name}.svelte`, import.meta.url)), 'utf8');

describe('the dialog’s question for unsaved form input', () => {
  it('follows the form while the page is there, and is answered with no once it is gone', () => {
    let open = false;
    const model = { hasDraft: () => false };
    const takeBack = offerDraft(model, () => open);
    expect(model.hasDraft()).toBe(false);
    open = true;
    expect(model.hasDraft()).toBe(true);
    takeBack();
    expect(model.hasDraft()).toBe(false);
    expect(() => offerDraft(undefined, () => true)()).not.toThrow();
  });

  it.each(['MaterialsPage', 'MachinesPage'])('is taken back by %s when it is unmounted', (name) => {
    const text = source(name);
    expect(text).toMatch(/const takeBack = (untrack\(\(\) => )?offerDraft\(model, /);
    // Handed to an effect as its teardown.
    expect(text).toMatch(/\$effect\(\(\) => takeBack\);|return takeBack;/);
    expect(text).not.toMatch(/\.hasDraft = /);
  });
});
