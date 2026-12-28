import { describe, expect, it } from 'vitest';
import profileJson from '$lib/data/profiles/fagor-8065.json';
import { t } from '$lib/i18n';
import { speedsRefusal } from './speedsUnread';
import type { Profile } from './types';

const profile = profileJson as unknown as Profile;

describe('a dialect whose spindle speeds are not read', () => {
  it('says why in one sentence, with the name of the profile', () => {
    const refusal = speedsRefusal(profile, 'bundled:scale_speed.py', 'Scale Spindle Speeds');
    expect(refusal && t(refusal.key, refusal.params)).toBe('Scale Spindle Speeds did not run: gEdit does not yet read the spindle speeds of programs for Fagor CNC 8065/8070, milling');
  });

  it('lets the other commands, scripts of the user and other dialects run', () => {
    expect(speedsRefusal(profile, 'bundled:tool_list.py', 'Tool list')).toBeNull();
    expect(speedsRefusal(profile, 'user:scale_speed.py', 'Mine')).toBeNull();
    const read = { ...profile, syntax: { ...profile.syntax, speedsUnread: undefined } };
    expect(speedsRefusal(read, 'bundled:scale_speed.py', 'Scale Spindle Speeds')).toBeNull();
  });
});
