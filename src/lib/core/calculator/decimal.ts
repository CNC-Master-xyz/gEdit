// Decimal text for the calculator: reading what was typed, rounding and comparing, on the digits
// and never through a JS number. Written by the prelude and frozen while step 1 is built.

import { formatNumber } from '$lib/core/nc/numberFormat';
import { canonicalDecimal } from '$lib/core/machines/numbers';
import type { DecimalText } from './types';

/** What was typed as decimal text: spaces around it, a leading `+` and a decimal comma are taken; null for anything else. */
export function parseDecimal(typed: string): DecimalText | null {
  const text = typed.trim().replace(',', '.').replace(/^\+/, '');
  if (!/^-?(?:\d+\.?\d*|\.\d+)$/.test(text)) return null;
  return canonicalDecimal(text);
}

/** Rounded half away from zero to `decimals`, without trailing zeros. */
export function roundDecimal(value: DecimalText, decimals: number): DecimalText {
  return formatNumber(value, null, { decimals, trailingZeros: 'drop', keepPoint: false, plusSign: 'never' });
}

/** -1, 0 or 1. */
export function compareDecimal(a: DecimalText, b: DecimalText): number {
  const [aInt, aFrac = ''] = a.replace('-', '').split('.');
  const [bInt, bFrac = ''] = b.replace('-', '').split('.');
  const scale = Math.max(aFrac.length, bFrac.length);
  const x = BigInt(`${a.startsWith('-') ? '-' : ''}${aInt || '0'}${aFrac.padEnd(scale, '0')}`);
  const y = BigInt(`${b.startsWith('-') ? '-' : ''}${bInt || '0'}${bFrac.padEnd(scale, '0')}`);
  return x < y ? -1 : x > y ? 1 : 0;
}
