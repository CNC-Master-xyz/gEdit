// What each profile costs detection, for the failure messages of the G7 budget tests: whoever
// adds a dialect and tips one over sees which profile, and which of its patterns, is dear.

import { detectScores, MAX_SNIFF_LINES } from '$lib/core/profiles/detect';
import { LineChars, needsOf, requiredChars } from '$lib/core/profiles/required';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { fastest } from './budget';

/** One profile alone on `text`, in milliseconds: its own share of a detection, at most. */
export function profileMs(cp: CompiledProfile, path: string, text: string): number {
  // One array for all runs: detection plans a list of profiles once.
  const alone = [cp];
  return fastest(15, () => void detectScores(alone, path, text));
}

/**
 * The profile's three dearest patterns on `text`: each on every line it may have to read (the
 * lines that hold its characters), and how many lines that is.
 */
function dearest(cp: CompiledProfile, text: string): string[] {
  const lines = text
    .split(/\r\n?|\n/)
    .map((line) => line.trim())
    .filter((line) => line !== '')
    .slice(0, MAX_SNIFF_LINES);
  const chars = new LineChars();
  return [...cp.re.detectVetoes, ...cp.re.detectContent.map((rule) => rule.re)]
    .map((re) => {
      const needs = needsOf(requiredChars(re));
      const read = lines.filter((line) => {
        chars.read(line);
        return chars.meets(needs);
      });
      const ms = fastest(5, () => void read.forEach((line) => re.test(line)));
      return { re, ms, read: read.length };
    })
    .sort((a, b) => b.ms - a.ms)
    .slice(0, 3)
    .map(({ re, ms, read }) => `      ${ms.toFixed(3)} ms on ${read} lines: ${re.source}`);
}

/** A table of every profile, dearest first, with the patterns of the three dearest. */
export function costReport(profiles: CompiledProfile[], path: string, text: string): string {
  const rows = profiles.map((cp) => ({ cp, ms: profileMs(cp, path, text) })).sort((a, b) => b.ms - a.ms);
  return [
    'each profile alone, ms:',
    ...rows.flatMap(({ cp, ms }, i) => [`  ${ms.toFixed(3)} ${cp.profile.id}`, ...(i < 3 ? dearest(cp, text) : [])]),
  ].join('\n');
}
