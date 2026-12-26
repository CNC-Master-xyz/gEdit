// What a line must hold before a detection pattern can match it at all.
//
// Detection runs every pattern of every profile over 400 lines, and most lines cannot match most
// patterns: a `G` rule on `N50 X10. Y4.`. Asking that with the pattern itself costs a scan of the
// line with a lookbehind at every position. `requiredChars` reads off a pattern's source which
// characters **every** match needs, once per pattern, and `LineChars` notes once per line which
// characters it holds, so most of those calls never happen.
//
// It only ever leaves a pattern out, never decides a match: whatever it is not certain of
// requires nothing, and the pattern then runs on every line as before. That holds for the
// built-in profiles and for a user's own alike (`required.test.ts`).

/**
 * The clauses a line has to meet: of each, at least one of its character codes. Letters are
 * listed in upper case and stand for both cases.
 */
export type Requirement = readonly (readonly number[])[];

/** A clause with more characters than this is met by nearly every line and not worth asking. */
const MAX_CLAUSE = 6;

/**
 * The code a required character is noted under, or -1 for one that is never required: anything
 * beyond ASCII, and the space and `_`, which `maskComments` writes where they did not stand
 * (`detectVariants` asks the unmasked line).
 */
function codeOf(c: number): number {
  if (c >= 0x61 && c <= 0x7a) return c - 0x20;
  return c > 0x20 && c < 0x7f && c !== 0x5f ? c : -1;
}

/** A construct this reader does not know: the pattern then requires nothing. */
class Unread extends Error {}

/** A recursive descent over the source of a pattern compiled without the `u` and `v` flags. */
class Reader {
  private at = 0;

  constructor(private readonly source: string) {}

  read(): number[][] {
    const clauses = this.alternation();
    if (this.at !== this.source.length) throw new Unread();
    return clauses;
  }

  /** `a|b|c`: what all branches require, and one of what each requires on its own. */
  private alternation(): number[][] {
    const branches = [this.sequence()];
    while (this.source[this.at] === '|') {
      this.at++;
      branches.push(this.sequence());
    }
    if (branches.length === 1) return branches[0];

    const keys = branches.map((clauses) => new Set(clauses.map((clause) => clause.join())));
    const out = branches[0].filter((clause) => keys.every((set) => set.has(clause.join())));
    const common = new Set(out.map((clause) => clause.join()));
    // Each branch's shortest clause of its own: `G1|G2` needs a `G`, and a `1` or a `2`.
    const own = branches.map((clauses) =>
      clauses.filter((clause) => !common.has(clause.join())).sort((a, b) => a.length - b.length)[0],
    );
    if (own.every((clause) => clause !== undefined)) {
      const any = new Set(own.flat());
      if (any.size <= MAX_CLAUSE) out.push([...any].sort((a, b) => a - b));
    }
    return out;
  }

  private sequence(): number[][] {
    const out: number[][] = [];
    while (this.at < this.source.length && this.source[this.at] !== '|' && this.source[this.at] !== ')') {
      const clauses = this.atom();
      if (this.minimum() > 0) out.push(...clauses);
    }
    return out;
  }

  /** The quantifier behind an atom: the least number of times it has to match. */
  private minimum(): number {
    const next = this.source[this.at];
    let min = 1;
    if (next === '*' || next === '?') {
      min = 0;
      this.at++;
    } else if (next === '+') {
      this.at++;
    } else {
      const braces = /^\{(\d+)(?:,\d*)?\}/.exec(this.source.slice(this.at));
      if (braces === null) return 1;
      min = Number(braces[1]);
      this.at += braces[0].length;
    }
    if (this.source[this.at] === '?') this.at++;
    return min;
  }

  private literal(c: string): number[][] {
    const code = codeOf(c.charCodeAt(0));
    return code < 0 ? [] : [[code]];
  }

  private atom(): number[][] {
    const c = this.source[this.at++];
    if (c === '(') return this.group();
    if (c === '[') return this.characterClass();
    if (c === '\\') {
      const escaped = this.source[this.at++];
      if (escaped === undefined) throw new Unread();
      if (/[bBdDsSwWtnrfv]/.test(escaped)) return [];
      // A backreference, a code point, `\k`, `\p`: not read.
      if (/[0-9A-Za-z]/.test(escaped)) throw new Unread();
      return this.literal(escaped);
    }
    if (c === '^' || c === '$' || c === '.') return [];
    if (c === '*' || c === '+' || c === '?') throw new Unread();
    return this.literal(c);
  }

  private group(): number[][] {
    let negated = false;
    if (this.source[this.at] === '?') {
      const opening = /^\?(?::|=|<=|!|<!|<[A-Za-z_$][\w$]*>)/.exec(this.source.slice(this.at));
      if (opening === null) throw new Unread();
      negated = opening[0].endsWith('!');
      this.at += opening[0].length;
    }
    const inner = this.alternation();
    if (this.source[this.at++] !== ')') throw new Unread();
    // A lookahead or lookbehind reads the same line, so what it needs the line needs.
    return negated ? [] : inner;
  }

  /** `[…]` requires one of its members, when they can all be listed and are few. */
  private characterClass(): number[][] {
    const codes = new Set<number>();
    let listable = true;
    if (this.source[this.at] === '^') {
      listable = false;
      this.at++;
    }
    /** One member: its character code, or -1 for a class escape that stands for many. */
    const member = (): number => {
      const c = this.source[this.at++];
      if (c === undefined) throw new Unread();
      if (c !== '\\') return c.charCodeAt(0);
      const escaped = this.source[this.at++];
      if (escaped === undefined) throw new Unread();
      if (/[dDsSwW]/.test(escaped)) return -1;
      if (escaped === 't') return 9;
      if (/[0-9A-Za-z]/.test(escaped)) throw new Unread();
      return escaped.charCodeAt(0);
    };
    const add = (c: number): void => {
      const code = codeOf(c);
      if (code < 0) listable = false;
      else codes.add(code);
    };
    while (this.source[this.at] !== ']') {
      const from = member();
      if (this.source[this.at] === '-' && this.source[this.at + 1] !== ']') {
        this.at++;
        const to = member();
        if (from < 0 || to < 0 || to - from > 0x7f) listable = false;
        else for (let c = from; c <= to; c++) add(c);
      } else {
        add(from);
      }
    }
    this.at++;
    return listable && codes.size > 0 && codes.size <= MAX_CLAUSE ? [[...codes].sort((a, b) => a - b)] : [];
  }
}

/**
 * The characters every match of `re` needs in its line. Empty, "nothing required", for a
 * pattern with the `u` or `v` flag and for anything the reader is not certain of.
 */
export function requiredChars(re: RegExp): Requirement {
  if (re.unicode || re.flags.includes('v')) return [];
  try {
    const clauses = new Reader(re.source).read();
    const unique = new Map(clauses.map((clause) => [clause.join(), clause]));
    // The single characters first: they rule a line out soonest.
    return [...unique.values()].sort((a, b) => a.length - b.length);
  } catch (error) {
    if (error instanceof Unread) return [];
    throw error;
  }
}

/**
 * Each character a pattern can be held to need has one of 64 bits, so a line is two numbers and
 * asking it a few `&`. The letters come first, both cases on one bit, then the digits and the
 * punctuation NC code writes; -1 for the rest.
 */
const BIT = new Int8Array(128).fill(-1);
for (let i = 0; i < 26; i++) BIT[0x41 + i] = BIT[0x61 + i] = i;
[...'0123456789$%()*+,-./:;=<>[]#"\'&?\\'].forEach((c, i) => (BIT[c.charCodeAt(0)] = 26 + i));

/** A `Requirement` as `LineChars.meets` asks it. */
export interface Needs {
  /** All of these bits, */
  low: number;
  high: number;
  /** and of each of these pairs (low, high) at least one. */
  any: number[];
}

export function needsOf(requirement: Requirement): Needs {
  const needs: Needs = { low: 0, high: 0, any: [] };
  for (const clause of requirement) {
    let low = 0;
    let high = 0;
    // A character without a bit cannot be asked for, and then neither can its clause.
    if (clause.some((code) => BIT[code] < 0)) continue;
    for (const code of clause) {
      const bit = BIT[code];
      if (bit < 32) low |= 1 << bit;
      else high |= 1 << (bit - 32);
    }
    if (clause.length === 1) {
      needs.low |= low;
      needs.high |= high;
    } else {
      needs.any.push(low, high);
    }
  }
  return needs;
}

/** Which characters the line last read holds. One instance serves a whole text. */
export class LineChars {
  private low = 0;
  private high = 0;
  /** The number of the line last read, from 1. */
  line = 0;

  read(text: string): void {
    let low = 0;
    let high = 0;
    for (let i = 0; i < text.length; i++) {
      const c = text.charCodeAt(i);
      if (c >= 128) continue;
      const bit = BIT[c];
      if (bit < 0) continue;
      if (bit < 32) low |= 1 << bit;
      else high |= 1 << (bit - 32);
    }
    this.low = low;
    this.high = high;
    this.line++;
  }

  /** Whether the line meets every clause. */
  meets(needs: Needs): boolean {
    const { low, high } = this;
    if ((low & needs.low) !== needs.low || (high & needs.high) !== needs.high) return false;
    const { any } = needs;
    for (let i = 0; i < any.length; i += 2) {
      if ((low & any[i]) === 0 && (high & any[i + 1]) === 0) return false;
    }
    return true;
  }
}
