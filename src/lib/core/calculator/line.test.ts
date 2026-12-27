import { describe, expect, it } from 'vitest';
import { evaluateLine, isPlainArithmetic } from './line';

describe('evaluateLine', () => {
  const tape = new Map([['r1', '0.3'], ['x', '-12.5']]);

  it('is exact, reads the tape, and reads names in any case', () => {
    expect(evaluateLine('0.1 + 0.2')).toEqual({ ok: true, value: '0.3' });
    expect(evaluateLine('X * 2 + R1', tape)).toEqual({ ok: true, value: '-24.7' });
    expect(evaluateLine('SIN(30)')).toEqual({ ok: true, value: '0.5' });
  });

  it('says why there is no result, by reason', () => {
    const reason = (text: string) => {
      const result = evaluateLine(text, tape);
      return result.ok ? result.value : result.issue.reason;
    };
    expect(['  ', '1 +', '12,5 + 1', 'r9', '1/0', 'sqrt(-1)', '99999*99999'].map(reason)).toEqual([
      'empty', 'syntax', 'decimalComma', 'unknownName', 'divisionByZero', 'outOfRange', 'tooLarge',
    ]);
  });

  it('names what is wrong', () => {
    const issue = (text: string, names = tape) => {
      const result = evaluateLine(text, names);
      return result.ok ? null : result.issue;
    };
    expect(issue('q + 1')).toEqual({ reason: 'unknownName', params: { name: 'q' } });
    expect(issue('sqrt(-4)')).toEqual({ reason: 'outOfRange', params: { fn: 'sqrt', value: '-4' } });
    expect(issue('2 +')?.params?.detail).toMatch(/expected at the end/);
    expect(issue('x', new Map([['x', 'abc']]))).toEqual({ reason: 'notANumber', params: { param: 'x' } });
    expect(issue('constructor')?.reason).toBe('unknownName');
  });

  it('answers a value that the next line can read, however small it is', () => {
    const tiny = evaluateLine('0.0000000000000123456789 * 0.0000000000000123456789');
    expect(tiny.ok).toBe(true);
    expect(evaluateLine('r1 * 2', new Map([['r1', tiny.ok ? tiny.value : '']])).ok).toBe(true);
    // A function keeps 15 digits, which for a small number stand far behind the point.
    const root = evaluateLine('sqrt(0.00000000000000000000000000000000000002)');
    expect(evaluateLine('r1 + 1', new Map([['r1', root.ok ? root.value : '']])).ok).toBe(true);
  });
});

describe('isPlainArithmetic', () => {
  it('takes numbers, operators and parentheses, and nothing the control could mean', () => {
    expect(['12.5+3.2', '(1 + 2) * 3', '-4/2'].map(isPlainArithmetic)).toEqual([true, true, true]);
    expect(['', 'X12.5', '#101+1', 'R1*2', 'sin(30)', 'pi', '1+', '1\n+2', '12,5'].map(isPlainArithmetic)).toEqual(Array(9).fill(false));
  });
});
