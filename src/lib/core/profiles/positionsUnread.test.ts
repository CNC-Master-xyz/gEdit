import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import profileJson from '$lib/data/profiles/heidenhain-iso.json';
import { t } from '$lib/i18n';
import { POSITION_COMMANDS, positionsRefusal } from './positionsUnread';
import type { Profile } from './types';

const fixture = (name: string): unknown =>
  JSON.parse(readFileSync(fileURLToPath(new URL(`../../../../tests/fixtures/heidenhain-iso/${name}`, import.meta.url)), 'utf8'));
const profile = profileJson as unknown as Profile;

describe('a dialect whose positions are not read', () => {
  it('refuses the commands the crate refuses', () => {
    expect(POSITION_COMMANDS).toEqual(fixture('position-commands.json'));
  });

  it('says why in one sentence, with the name of the profile', () => {
    const refusal = positionsRefusal(profile, 'bundled:translate.py', 'Translate');
    expect(refusal && t(refusal.key, refusal.params)).toBe('Translate did not run: gEdit does not yet read the positions of programs for Heidenhain DIN/ISO');
  });

  // The sentence ends with the name, so a name with a comma in it, a user's own or a shipped one,
  // does not break it.
  it('takes a name with a comma in it at the end of the sentence', () => {
    const own = { ...profile, name: 'My control, hall 2' };
    const refusal = positionsRefusal(own, 'bundled:translate.py', 'Translate');
    expect(refusal && t(refusal.key, refusal.params)).toBe('Translate did not run: gEdit does not yet read the positions of programs for My control, hall 2');
  });

  it('lets the other commands, scripts of the user and other dialects run', () => {
    expect(positionsRefusal(profile, 'bundled:tool_list.py', 'Tool list')).toBeNull();
    expect(positionsRefusal(profile, 'user:translate.py', 'Mine')).toBeNull();
    const read = { ...profile, syntax: { ...profile.syntax, positionsUnread: undefined } };
    expect(positionsRefusal(read, 'bundled:translate.py', 'Translate')).toBeNull();
  });
});
