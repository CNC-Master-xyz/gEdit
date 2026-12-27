import { describe, expect, it } from 'vitest';
import { compareDecimal, parseDecimal, roundDecimal } from './decimal';

describe('parseDecimal', () => {
  it('takes a decimal comma, a plus, spaces and a bare point', () => {
    expect(['12,5', ' +3.20 ', '.5', '5.', '-0.0', '007'].map(parseDecimal)).toEqual(['12.5', '3.2', '0.5', '5', '0', '7']);
  });
  it('refuses anything else', () => {
    expect(['', '-', '.', '1,234.5', '1e3', '12mm', '1 2', '--1'].map(parseDecimal)).toEqual(Array(8).fill(null));
  });
});

describe('roundDecimal', () => {
  it('rounds half away from zero on the digits, without trailing zeros', () => {
    expect(roundDecimal('1.0005', 3)).toBe('1.001');
    expect(roundDecimal('-1.0005', 3)).toBe('-1.001');
    expect(roundDecimal('2.5', 0)).toBe('3');
    expect(roundDecimal('9.9996', 3)).toBe('10');
    expect(roundDecimal('12.5', 3)).toBe('12.5');
    expect(roundDecimal('-0.0001', 3)).toBe('0');
    expect(roundDecimal('123456789012.3456', 2)).toBe('123456789012.35');
  });
});

describe('compareDecimal', () => {
  it('compares the digits, not the text', () => {
    expect(compareDecimal('10', '9.99')).toBe(1);
    expect(compareDecimal('-10', '-9.99')).toBe(-1);
    expect(compareDecimal('0.10', '0.1')).toBe(0);
    expect(compareDecimal('-0.5', '0.5')).toBe(-1);
    expect(compareDecimal('0', '-0')).toBe(0);
  });
});
