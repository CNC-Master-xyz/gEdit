// The message of each reason (`types.ts`). The texts belong to the packages: `i18n/en/calculatorCore.ts` and `calculatorLink.ts`.

import type { Msg } from '$lib/app/types';
import { EVAL_REASONS, type CalcIssue } from './types';

const EVAL = new Set<string>(EVAL_REASONS);

export function issueMsg(issue: CalcIssue): Msg {
  const key = EVAL.has(issue.reason) ? `calculatorCore.error.${issue.reason}` : `calculatorLink.refusal.${issue.reason}`;
  return issue.params === undefined ? { key } : { key, params: issue.params };
}
