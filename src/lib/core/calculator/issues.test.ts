// Every reason has a message, and every message a reason.

import { describe, expect, it } from 'vitest';
import { hasKey, t } from '$lib/i18n';
import calculatorCore from '$lib/i18n/en/calculatorCore';
import calculatorLink from '$lib/i18n/en/calculatorLink';
import { issueMsg } from './issues';
import { EVAL_REASONS, LINK_REASONS } from './types';

describe('issueMsg', () => {
  it('has a message for every reason, and no message is left over', () => {
    expect([...EVAL_REASONS, ...LINK_REASONS].filter((reason) => !hasKey(issueMsg({ reason }).key))).toEqual([]);
    expect(Object.keys(calculatorCore.error).sort()).toEqual([...EVAL_REASONS].sort());
    expect(Object.keys(calculatorLink.refusal).sort()).toEqual([...LINK_REASONS].sort());
  });

  it('carries the parameters of the message', () => {
    const msg = issueMsg({ reason: 'unknownName', params: { name: 'r7' } });
    expect(t(msg.key, msg.params)).toBe('There is no value named r7 on the tape.');
  });
});
