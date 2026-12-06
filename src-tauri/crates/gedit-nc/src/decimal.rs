//! Exact decimal numbers with the arithmetic of Python's `decimal` module.
//!
//! The Python scripts compute with `decimal.Decimal`, and their answers are compared with
//! this crate's byte for byte, so a number here is what it is there: a sign, a coefficient
//! of decimal digits and an exponent (`1.50` is `150E-2`, not `15E-1`), and every operation
//! rounds its result to the precision of a [`Context`] the way the General Decimal
//! Arithmetic specification says. No infinities, no NaN and no exponent limits: the scripts
//! never produce the first two, and the third lie far outside anything an NC program writes.

use std::cmp::Ordering;

/// How a result that does not fit the precision is rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// To the nearest; a tie to the even digit (Python's default).
    HalfEven,
    /// To the nearest; a tie away from zero.
    HalfUp,
}

/// The precision and rounding of an operation (`decimal.Context`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub prec: usize,
    pub rounding: Rounding,
}

impl Context {
    /// Python's default context: 28 digits, ties to even.
    pub const DEFAULT: Context = Context {
        prec: 28,
        rounding: Rounding::HalfEven,
    };

    pub fn new(prec: usize, rounding: Rounding) -> Context {
        Context { prec, rounding }
    }
}

/// `sign * digits * 10^exp`. `digits` are the coefficient's decimal digits (values 0 to 9),
/// most significant first, never empty and without leading zeros (zero is one `0`).
#[derive(Clone, Debug)]
pub struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exp: i64,
}

// --- unsigned digit strings ---------------------------------------------------

fn strip(mut digits: Vec<u8>) -> Vec<u8> {
    let lead = digits.iter().take_while(|d| **d == 0).count();
    if lead == digits.len() {
        return vec![0];
    }
    if lead > 0 {
        digits.drain(..lead);
    }
    digits
}

fn is_zero(digits: &[u8]) -> bool {
    digits.iter().all(|d| *d == 0)
}

fn cmp_digits(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn add_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = vec![0u8; long.len() + 1];
    let mut carry = 0u8;
    for i in 0..long.len() {
        let x = long[long.len() - 1 - i];
        let y = if i < short.len() {
            short[short.len() - 1 - i]
        } else {
            0
        };
        let sum = x + y + carry;
        out[long.len() - i] = sum % 10;
        carry = sum / 10;
    }
    out[0] = carry;
    strip(out)
}

/// `a - b` for `a >= b`.
fn sub_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = a.to_vec();
    let mut borrow = 0i8;
    for i in 0..a.len() {
        let x = a[a.len() - 1 - i] as i8;
        let y = if i < b.len() {
            b[b.len() - 1 - i] as i8
        } else {
            0
        };
        let mut diff = x - y - borrow;
        borrow = 0;
        if diff < 0 {
            diff += 10;
            borrow = 1;
        }
        out[a.len() - 1 - i] = diff as u8;
    }
    strip(out)
}

fn mul_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut cells = vec![0u32; a.len() + b.len()];
    for (i, x) in a.iter().rev().enumerate() {
        if *x == 0 {
            continue;
        }
        for (j, y) in b.iter().rev().enumerate() {
            cells[i + j] += (*x as u32) * (*y as u32);
        }
        // Keep every cell small: one row adds at most 81 to a cell.
        if i % 1000 == 999 {
            carry_cells(&mut cells);
        }
    }
    carry_cells(&mut cells);
    strip(cells.iter().rev().map(|c| *c as u8).collect())
}

fn carry_cells(cells: &mut [u32]) {
    let mut carry = 0u32;
    for cell in cells.iter_mut() {
        let total = *cell + carry;
        *cell = total % 10;
        carry = total / 10;
    }
    debug_assert_eq!(carry, 0);
}

/// `(a // b, a % b)` for `b != 0`.
fn divmod_digits(a: &[u8], b: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut quotient = Vec::with_capacity(a.len());
    let mut rest: Vec<u8> = vec![0];
    for digit in a {
        if is_zero(&rest) {
            rest = vec![*digit];
        } else {
            rest.push(*digit);
        }
        let mut count = 0u8;
        while cmp_digits(&rest, b) != Ordering::Less {
            rest = sub_digits(&rest, b);
            count += 1;
        }
        quotient.push(count);
    }
    (strip(quotient), rest)
}

fn shifted(digits: &[u8], zeros: usize) -> Vec<u8> {
    if is_zero(digits) {
        return vec![0];
    }
    let mut out = digits.to_vec();
    out.resize(digits.len() + zeros, 0);
    out
}

fn increment(digits: &[u8]) -> Vec<u8> {
    add_digits(digits, &[1])
}

/// `decimal._round_*`: what rounding `digits` to its first `keep` digits does. `1` rounds
/// away from zero, `0` drops only zeros, `-1` rounds toward zero.
fn round_direction(digits: &[u8], keep: usize, rounding: Rounding) -> i8 {
    let half_up = |digits: &[u8]| {
        if digits[keep] >= 5 {
            1
        } else if is_zero(&digits[keep..]) {
            0
        } else {
            -1
        }
    };
    match rounding {
        Rounding::HalfUp => half_up(digits),
        Rounding::HalfEven => {
            let exact_half = digits[keep] == 5 && is_zero(&digits[keep + 1..]);
            if exact_half && (keep == 0 || digits[keep - 1].is_multiple_of(2)) {
                -1
            } else {
                half_up(digits)
            }
        }
    }
}

impl Decimal {
    fn from_parts(negative: bool, digits: Vec<u8>, exp: i64) -> Decimal {
        Decimal {
            negative,
            digits: strip(digits),
            exp,
        }
    }

    pub fn zero() -> Decimal {
        Decimal::from_parts(false, vec![0], 0)
    }

    pub fn from_int(value: i64) -> Decimal {
        let digits = value
            .unsigned_abs()
            .to_string()
            .bytes()
            .map(|b| b - b'0')
            .collect();
        Decimal::from_parts(value < 0, digits, 0)
    }

    /// `Decimal(text)` for a finite number: an optional sign, digits with an optional point
    /// (`12`, `12.`, `.5`), an optional exponent (`1E-7`), blanks around it. Exact, never
    /// rounded. `None` for anything else, which is where Python raises.
    pub fn parse(text: &str) -> Option<Decimal> {
        let text = text.trim_matches(|c: char| c.is_whitespace());
        let bytes = text.as_bytes();
        let mut at = 0;
        let mut negative = false;
        if let Some(sign) = bytes.first() {
            if *sign == b'-' || *sign == b'+' {
                negative = *sign == b'-';
                at = 1;
            }
        }
        let mut digits = Vec::new();
        let mut fraction = 0i64;
        let mut seen_point = false;
        let mut seen_digit = false;
        while at < bytes.len() {
            let b = bytes[at];
            if b.is_ascii_digit() {
                digits.push(b - b'0');
                seen_digit = true;
                if seen_point {
                    fraction += 1;
                }
            } else if b == b'.' && !seen_point {
                seen_point = true;
            } else {
                break;
            }
            at += 1;
        }
        if !seen_digit {
            return None;
        }
        let mut exp = 0i64;
        if at < bytes.len() {
            if bytes[at] != b'e' && bytes[at] != b'E' {
                return None;
            }
            let rest = &text[at + 1..];
            let unsigned = rest.strip_prefix(['+', '-']).unwrap_or(rest);
            if unsigned.is_empty() || !unsigned.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            exp = rest.parse().ok()?;
        }
        Some(Decimal::from_parts(negative, digits, exp - fraction))
    }

    pub fn is_zero(&self) -> bool {
        is_zero(&self.digits)
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// The number of digits of the coefficient (`len(value.as_tuple().digits)`).
    pub fn digit_count(&self) -> usize {
        self.digits.len()
    }

    pub fn exponent(&self) -> i64 {
        self.exp
    }

    /// `Decimal._fix`: the value rounded to the context's precision.
    fn fix(self, ctx: Context) -> Decimal {
        if self.digits.len() <= ctx.prec || self.is_zero() {
            return self;
        }
        let keep = ctx.prec;
        let direction = round_direction(&self.digits, keep, ctx.rounding);
        let mut exp = self.exp + (self.digits.len() - keep) as i64;
        let mut coefficient = if keep == 0 {
            vec![0]
        } else {
            self.digits[..keep].to_vec()
        };
        if direction > 0 {
            coefficient = increment(&coefficient);
            if coefficient.len() > ctx.prec {
                coefficient.pop();
                exp += 1;
            }
        }
        Decimal::from_parts(self.negative, coefficient, exp)
    }

    /// `Decimal._rescale`: the value with the exponent `exp`, rounded where digits go.
    fn rescale(&self, exp: i64, rounding: Rounding) -> Decimal {
        if self.is_zero() {
            return Decimal::from_parts(self.negative, vec![0], exp);
        }
        if self.exp >= exp {
            let zeros = (self.exp - exp) as usize;
            return Decimal::from_parts(self.negative, shifted(&self.digits, zeros), exp);
        }
        let wanted = self.digits.len() as i64 + self.exp - exp;
        let one = [1u8];
        let (digits, keep): (&[u8], usize) = if wanted < 0 {
            (&one, 0)
        } else {
            (&self.digits, wanted as usize)
        };
        let direction = round_direction(digits, keep, rounding);
        let mut coefficient = if keep == 0 {
            vec![0]
        } else {
            digits[..keep].to_vec()
        };
        if direction > 0 {
            coefficient = increment(&coefficient);
        }
        Decimal::from_parts(self.negative, coefficient, exp)
    }

    pub fn neg(&self) -> Decimal {
        let mut out = self.clone();
        out.negative = !out.negative;
        out
    }

    pub fn abs(&self) -> Decimal {
        let mut out = self.clone();
        out.negative = false;
        out
    }

    /// `self + other` in `ctx`.
    pub fn add(&self, other: &Decimal, ctx: Context) -> Decimal {
        let exp = self.exp.min(other.exp);
        if self.is_zero() && other.is_zero() {
            return Decimal::from_parts(self.negative && other.negative, vec![0], exp).fix(ctx);
        }
        if self.is_zero() {
            let exp = exp.max(other.exp - ctx.prec as i64 - 1);
            return other.rescale(exp, ctx.rounding).fix(ctx);
        }
        if other.is_zero() {
            let exp = exp.max(self.exp - ctx.prec as i64 - 1);
            return self.rescale(exp, ctx.rounding).fix(ctx);
        }

        // `decimal._normalize`: both to one exponent. An operand too small to reach the
        // result's digits is replaced by a 1 just below them, which rounds the same way.
        let (mut a, mut b) = (self.clone(), other.clone());
        {
            let (big, small) = if a.exp < b.exp {
                (&mut b, &mut a)
            } else {
                (&mut a, &mut b)
            };
            let big_len = big.digits.len() as i64;
            let small_len = small.digits.len() as i64;
            let floor = big.exp + (-1i64).min(big_len - ctx.prec as i64 - 2);
            if small_len + small.exp - 1 < floor {
                small.digits = vec![1];
                small.exp = floor;
            }
            big.digits = shifted(&big.digits, (big.exp - small.exp) as usize);
            big.exp = small.exp;
        }

        let (negative, digits) = if a.negative != b.negative {
            match cmp_digits(&a.digits, &b.digits) {
                Ordering::Equal => return Decimal::from_parts(false, vec![0], exp).fix(ctx),
                Ordering::Greater => (a.negative, sub_digits(&a.digits, &b.digits)),
                Ordering::Less => (b.negative, sub_digits(&b.digits, &a.digits)),
            }
        } else {
            (a.negative, add_digits(&a.digits, &b.digits))
        };
        Decimal::from_parts(negative, digits, a.exp).fix(ctx)
    }

    /// `self - other` in `ctx`.
    pub fn sub(&self, other: &Decimal, ctx: Context) -> Decimal {
        self.add(&other.neg(), ctx)
    }

    /// `self * other` in `ctx`.
    pub fn mul(&self, other: &Decimal, ctx: Context) -> Decimal {
        let negative = self.negative != other.negative;
        let exp = self.exp + other.exp;
        if self.is_zero() || other.is_zero() {
            return Decimal::from_parts(negative, vec![0], exp).fix(ctx);
        }
        Decimal::from_parts(negative, mul_digits(&self.digits, &other.digits), exp).fix(ctx)
    }

    /// `self / other` in `ctx`, or `None` for a division by zero.
    pub fn div(&self, other: &Decimal, ctx: Context) -> Option<Decimal> {
        if other.is_zero() {
            return None;
        }
        let negative = self.negative != other.negative;
        if self.is_zero() {
            return Some(Decimal::from_parts(negative, vec![0], self.exp - other.exp).fix(ctx));
        }
        let shift = other.digits.len() as i64 - self.digits.len() as i64 + ctx.prec as i64 + 1;
        let mut exp = self.exp - other.exp - shift;
        let (mut coefficient, rest) = if shift >= 0 {
            divmod_digits(&shifted(&self.digits, shift as usize), &other.digits)
        } else {
            divmod_digits(&self.digits, &shifted(&other.digits, (-shift) as usize))
        };
        if !is_zero(&rest) {
            // Not exact: a sticky digit, so that the rounding below sees the rest.
            if coefficient[coefficient.len() - 1] % 5 == 0 {
                coefficient = increment(&coefficient);
            }
        } else {
            // Exact: as close to the ideal exponent as the zeros allow.
            let ideal = self.exp - other.exp;
            while exp < ideal && coefficient.len() > 1 && coefficient[coefficient.len() - 1] == 0 {
                coefficient.pop();
                exp += 1;
            }
            if exp < ideal && is_zero(&coefficient) {
                exp = ideal;
            }
        }
        Some(Decimal::from_parts(negative, coefficient, exp).fix(ctx))
    }

    /// `self.quantize(Decimal(1).scaleb(exp), rounding)` in `ctx`: the value with exactly
    /// the exponent `exp`. `None` where Python raises `InvalidOperation`, because the result
    /// would have more digits than the precision.
    pub fn quantize(&self, exp: i64, rounding: Rounding, ctx: Context) -> Option<Decimal> {
        if self.is_zero() {
            return Some(Decimal::from_parts(self.negative, vec![0], exp));
        }
        let adjusted = self.exp + self.digits.len() as i64 - 1;
        if adjusted - exp + 1 > ctx.prec as i64 {
            return None;
        }
        let out = self.rescale(exp, rounding);
        if out.digits.len() > ctx.prec {
            return None;
        }
        Some(out)
    }

    /// `self.normalize()` in `ctx`: rounded to the precision, then without trailing zeros.
    pub fn normalize(&self, ctx: Context) -> Decimal {
        let mut out = self.clone().fix(ctx);
        if out.is_zero() {
            return Decimal::from_parts(out.negative, vec![0], 0);
        }
        while out.digits[out.digits.len() - 1] == 0 {
            out.digits.pop();
            out.exp += 1;
        }
        out
    }

    /// `self.scaleb(by)` in `ctx`: the exponent moved, the digits kept.
    pub fn scaleb(&self, by: i64, ctx: Context) -> Decimal {
        Decimal::from_parts(self.negative, self.digits.clone(), self.exp + by).fix(ctx)
    }

    /// The numeric order (`Decimal.__lt__` and friends): `1.50 == 1.5`, `-0 == 0`.
    pub fn compare(&self, other: &Decimal) -> Ordering {
        match (self.is_zero(), other.is_zero()) {
            (true, true) => return Ordering::Equal,
            (true, false) => {
                return if other.negative {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (false, true) => {
                return if self.negative {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (false, false) => {}
        }
        if self.negative != other.negative {
            return if self.negative {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let magnitude = {
            let (a, b) = (
                self.exp + self.digits.len() as i64,
                other.exp + other.digits.len() as i64,
            );
            a.cmp(&b).then_with(|| {
                let width = self.digits.len().max(other.digits.len());
                let digit = |digits: &[u8], i: usize| digits.get(i).copied().unwrap_or(0);
                (0..width)
                    .map(|i| digit(&self.digits, i).cmp(&digit(&other.digits, i)))
                    .find(|order| *order != Ordering::Equal)
                    .unwrap_or(Ordering::Equal)
            })
        };
        if self.negative {
            magnitude.reverse()
        } else {
            magnitude
        }
    }

    fn digit_text(digits: &[u8]) -> String {
        digits.iter().map(|d| (b'0' + d) as char).collect()
    }

    /// `format(value, "f")`: every digit, never an exponent (`1E+2` is `100`).
    pub fn to_plain(&self) -> String {
        let value = if self.is_zero() && self.exp > 0 {
            Decimal::from_parts(self.negative, vec![0], 0)
        } else {
            self.clone()
        };
        let count = value.digits.len() as i64;
        let point = value.exp + count;
        let (whole, fraction) = if point < 0 {
            (
                "0".to_string(),
                "0".repeat((-point) as usize) + &Decimal::digit_text(&value.digits),
            )
        } else if point > count {
            (
                Decimal::digit_text(&value.digits) + &"0".repeat((point - count) as usize),
                String::new(),
            )
        } else {
            let (left, right) = value.digits.split_at(point as usize);
            (
                if left.is_empty() {
                    "0".to_string()
                } else {
                    Decimal::digit_text(left)
                },
                Decimal::digit_text(right),
            )
        };
        let mut out = String::new();
        if value.negative {
            out.push('-');
        }
        out.push_str(&whole);
        if !fraction.is_empty() {
            out.push('.');
            out.push_str(&fraction);
        }
        out
    }

    /// `str(value)`: scientific notation where Python uses it (`1E+2`, `1E-7`).
    pub fn to_python_string(&self) -> String {
        let count = self.digits.len() as i64;
        let left = self.exp + count;
        let point = if self.exp <= 0 && left > -6 { left } else { 1 };
        let text = Decimal::digit_text(&self.digits);
        let (whole, fraction) = if point <= 0 {
            (
                "0".to_string(),
                format!(".{}{}", "0".repeat((-point) as usize), text),
            )
        } else if point >= count {
            (
                text.clone() + &"0".repeat((point - count) as usize),
                String::new(),
            )
        } else {
            (
                text[..point as usize].to_string(),
                format!(".{}", &text[point as usize..]),
            )
        };
        let exponent = if left == point {
            String::new()
        } else {
            format!("E{:+}", left - point)
        };
        format!(
            "{}{}{}{}",
            if self.negative { "-" } else { "" },
            whole,
            fraction,
            exponent
        )
    }
}

/// A whole number below 2^256, as four 64-bit limbs, least significant first: wide enough
/// for the coefficient a square root of up to 38 digits works on (77 digits).
type U256 = [u64; 4];

/// The most digits a [`U256`] always holds (10^77 < 2^256).
const U256_DIGITS: usize = 77;

fn u256_of_digits(digits: &[u8]) -> U256 {
    let mut out = [0u64; 4];
    for digit in digits {
        let mut carry = *digit as u128;
        for limb in out.iter_mut() {
            let wide = (*limb as u128) * 10 + carry;
            *limb = wide as u64;
            carry = wide >> 64;
        }
    }
    out
}

/// `value * value`, which always fits: `value` is below 2^128.
fn u256_square(value: u128) -> U256 {
    let (lo, hi) = (value as u64 as u128, value >> 64);
    let low = lo * lo;
    let cross = lo * hi;
    let high = hi * hi;
    // low + (2 * cross << 64) + (high << 128), with the carries.
    let (cross_lo, cross_hi) = (cross as u64 as u128, cross >> 64);
    let mid = (low >> 64) + 2 * cross_lo;
    let top = high + 2 * cross_hi + (mid >> 64);
    [low as u64, mid as u64, top as u64, (top >> 64) as u64]
}

fn u256_cmp(a: &U256, b: &U256) -> Ordering {
    a.iter().rev().cmp(b.iter().rev())
}

/// `(isqrt(digits), isqrt(digits)^2 == digits)` for a digit string of at most
/// [`U256_DIGITS`] digits, bit by bit on machine words.
fn isqrt_small(digits: &[u8]) -> (Vec<u8>, bool) {
    let value = u256_of_digits(digits);
    let bits = value
        .iter()
        .rposition(|limb| *limb != 0)
        .map_or(0, |top| 64 * top + 64 - value[top].leading_zeros() as usize);
    let mut root = 0u128;
    for bit in (0..bits.div_ceil(2)).rev() {
        let trial = root | (1u128 << bit);
        if u256_cmp(&u256_square(trial), &value) != Ordering::Greater {
            root = trial;
        }
    }
    let exact = u256_cmp(&u256_square(root), &value) == Ordering::Equal;
    let text = root.to_string();
    (text.bytes().map(|b| b - b'0').collect(), exact)
}

/// `(isqrt(digits), isqrt(digits)^2 == digits)`.
fn isqrt_exact(digits: &[u8]) -> (Vec<u8>, bool) {
    let digits = strip(digits.to_vec());
    if digits.len() <= U256_DIGITS {
        return isqrt_small(&digits);
    }
    let root = isqrt_digits(&digits);
    let exact = cmp_digits(&mul_digits(&root, &root), &digits) == Ordering::Equal;
    (root, exact)
}

/// The integer square root of a digit string: the largest `n` with `n * n <= digits`.
fn isqrt_digits(digits: &[u8]) -> Vec<u8> {
    // The schoolbook method, two digits at a time.
    let mut padded = Vec::with_capacity(digits.len() + 1);
    if !digits.len().is_multiple_of(2) {
        padded.push(0);
    }
    padded.extend_from_slice(digits);
    let mut root: Vec<u8> = vec![0];
    let mut rest: Vec<u8> = vec![0];
    for pair in padded.chunks(2) {
        rest = if is_zero(&rest) {
            strip(pair.to_vec())
        } else {
            let mut next = rest.clone();
            next.extend_from_slice(pair);
            next
        };
        // The largest d with (20 * root + d) * d <= rest.
        let twenty = mul_digits(&root, &[2, 0]);
        let mut digit = 0u8;
        let mut taken: Vec<u8> = vec![0];
        for d in (1..=9u8).rev() {
            let trial = mul_digits(&add_digits(&twenty, &[d]), &[d]);
            if cmp_digits(&trial, &rest) != Ordering::Greater {
                digit = d;
                taken = trial;
                break;
            }
        }
        rest = sub_digits(&rest, &taken);
        root = if is_zero(&root) {
            vec![digit]
        } else {
            let mut next = root.clone();
            next.push(digit);
            next
        };
    }
    strip(root)
}

impl Decimal {
    /// `self.sqrt()` in `ctx` (`Decimal.sqrt`): correctly rounded, ties to even, and an exact
    /// root with the ideal exponent. `None` for a negative number, where Python raises.
    pub fn sqrt(&self, ctx: Context) -> Option<Decimal> {
        let half = |exp: i64| exp.div_euclid(2);
        if self.is_zero() {
            return Some(Decimal::from_parts(self.negative, vec![0], half(self.exp)).fix(ctx));
        }
        if self.negative {
            return None;
        }
        let prec = ctx.prec as i64 + 1;
        let count = self.digits.len() as i64;
        let mut e = half(self.exp);
        let (mut c, l) = if self.exp.rem_euclid(2) == 1 {
            (shifted(&self.digits, 1), (count >> 1) + 1)
        } else {
            (self.digits.clone(), (count + 1) >> 1)
        };
        let shift = prec - l;
        let mut exact = true;
        if shift >= 0 {
            c = shifted(&c, 2 * shift as usize);
        } else {
            let drop = 2 * (-shift) as usize;
            if drop >= c.len() {
                exact = is_zero(&c);
                c = vec![0];
            } else {
                exact = is_zero(&c[c.len() - drop..]);
                c.truncate(c.len() - drop);
            }
        }
        e -= shift;
        let (mut n, square) = isqrt_exact(&c);
        exact = exact && square;
        if exact {
            if shift >= 0 {
                let keep = n.len().saturating_sub(shift as usize);
                n = if keep == 0 {
                    vec![0]
                } else {
                    n[..keep].to_vec()
                };
            } else {
                n = shifted(&n, (-shift) as usize);
            }
            e += shift;
        } else if n[n.len() - 1].is_multiple_of(5) {
            n = increment(&n);
        }
        let half_even = Context::new(ctx.prec, Rounding::HalfEven);
        Some(Decimal::from_parts(false, n, e).fix(half_even))
    }

    /// Whether `other` is this number written the same way: the same sign, digits and
    /// exponent (`1.5` and `1.50` are equal numbers, but not the same).
    pub fn is_same(&self, other: &Decimal) -> bool {
        self.negative == other.negative && self.exp == other.exp && self.digits == other.digits
    }

    /// Whether the value is a whole number (`value == value.to_integral_value()`).
    pub fn is_integral(&self) -> bool {
        if self.exp >= 0 || self.is_zero() {
            return true;
        }
        let fraction = (-self.exp) as usize;
        fraction < self.digits.len() && is_zero(&self.digits[self.digits.len() - fraction..])
            || fraction >= self.digits.len() && is_zero(&self.digits)
    }

    /// `int(value)`: the whole part, toward zero; `None` when it does not fit an `i64`.
    pub fn to_i64(&self) -> Option<i64> {
        let whole = self.rescale_toward_zero();
        let text = Decimal::digit_text(&whole);
        let value: i64 = text.parse().ok()?;
        Some(if self.negative { -value } else { value })
    }

    /// The digits of the whole part (the fraction cut off).
    fn rescale_toward_zero(&self) -> Vec<u8> {
        if self.exp >= 0 {
            return shifted(&self.digits, self.exp as usize);
        }
        let fraction = (-self.exp) as usize;
        if fraction >= self.digits.len() {
            return vec![0];
        }
        strip(self.digits[..self.digits.len() - fraction].to_vec())
    }

    /// `int(value) % modulus` the way Python counts it (never negative), for a small modulus.
    pub fn int_mod(&self, modulus: u32) -> u32 {
        let whole = self.rescale_toward_zero();
        let mut rest = 0u32;
        for digit in &whole {
            rest = (rest * 10 + *digit as u32) % modulus;
        }
        if self.negative && rest != 0 {
            modulus - rest
        } else {
            rest
        }
    }

    /// `float(value)`: the nearest double.
    pub fn to_f64(&self) -> f64 {
        let text = format!(
            "{}{}e{}",
            if self.negative { "-" } else { "" },
            Decimal::digit_text(&self.digits),
            self.exp
        );
        text.parse().unwrap_or(f64::NAN)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Decimal) -> bool {
        self.compare(other) == Ordering::Equal
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.compare(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        Decimal::parse(text).unwrap_or_else(|| panic!("{}", text))
    }

    #[test]
    fn a_number_keeps_its_digits_and_its_exponent() {
        assert_eq!(dec("1.50").to_python_string(), "1.50");
        assert_eq!(dec("-.5").to_python_string(), "-0.5");
        assert_eq!(dec("12.").to_python_string(), "12");
        assert_eq!(dec("1E+2").to_python_string(), "1E+2");
        assert_eq!(dec("1E+2").to_plain(), "100");
        assert_eq!(dec("0.0000001").to_python_string(), "1E-7");
        assert_eq!(dec("0.0000001").to_plain(), "0.0000001");
        assert_eq!(dec("-0").to_plain(), "-0");
        assert!(Decimal::parse("1,5").is_none());
        assert!(Decimal::parse("").is_none());
        assert!(Decimal::parse(".").is_none());
    }

    #[test]
    fn the_arithmetic_rounds_the_way_python_does() {
        let ctx = Context::DEFAULT;
        assert_eq!(dec("1.1").add(&dec("2.20"), ctx).to_python_string(), "3.30");
        assert_eq!(dec("1").sub(&dec("1.00"), ctx).to_python_string(), "0.00");
        assert_eq!(dec("1.5").mul(&dec("-2"), ctx).to_python_string(), "-3.0");
        assert_eq!(
            dec("1").div(&dec("3"), ctx).unwrap().to_python_string(),
            "0.3333333333333333333333333333"
        );
        assert_eq!(
            dec("2").div(&dec("3"), ctx).unwrap().to_python_string(),
            "0.6666666666666666666666666667"
        );
        assert_eq!(
            dec("10").div(&dec("4"), ctx).unwrap().to_python_string(),
            "2.5"
        );
        assert_eq!(
            dec("100").div(&dec("10"), ctx).unwrap().to_python_string(),
            "10"
        );
        assert!(dec("1").div(&dec("0"), ctx).is_none());
        let three = Context::new(3, Rounding::HalfEven);
        assert_eq!(
            dec("12.25").mul(&dec("1"), three).to_python_string(),
            "12.2"
        );
        assert_eq!(
            dec("12.35").mul(&dec("1"), three).to_python_string(),
            "12.4"
        );
        assert_eq!(
            dec("999.9").mul(&dec("1"), three).to_python_string(),
            "1.00E+3"
        );
    }

    #[test]
    fn the_word_sized_square_root_is_the_digit_by_digit_one() {
        let digits = |text: &str| text.bytes().map(|b| b - b'0').collect::<Vec<u8>>();
        let mut cases: Vec<Vec<u8>> = ["0", "1", "2", "3", "4", "8", "9", "10", "99", "100"]
            .iter()
            .map(|t| digits(t))
            .collect();
        cases.push(vec![9; U256_DIGITS]);
        cases.push(digits(&format!("1{}", "0".repeat(U256_DIGITS - 1))));
        // The largest root the words give: (2^128 - 1)^2 = 2^256 - 2^129 + 1.
        assert_eq!(u256_square(u128::MAX), [1, 0, u64::MAX - 1, u64::MAX]);
        // A spread of lengths and digits, squares among them.
        let mut seed = 0x2545F4914F6CDD1Du64;
        for length in 1..=U256_DIGITS {
            for _ in 0..20 {
                let mut value = Vec::with_capacity(length);
                for _ in 0..length {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    value.push((seed % 10) as u8);
                }
                cases.push(strip(value));
            }
            let root = strip(vec![7; length.div_ceil(2)]);
            let squared = mul_digits(&root, &root);
            if squared.len() <= U256_DIGITS {
                cases.push(increment(&squared));
                cases.push(sub_digits(&squared, &[1]));
                cases.push(squared);
            }
        }
        for case in cases {
            let (root, exact) = isqrt_small(&case);
            let slow = isqrt_digits(&case);
            assert_eq!(root, slow, "{:?}", case);
            assert_eq!(
                exact,
                cmp_digits(&mul_digits(&slow, &slow), &case) == Ordering::Equal,
                "{:?}",
                case
            );
        }
    }

    #[test]
    fn quantize_normalize_and_order() {
        let ctx = Context::new(80, Rounding::HalfUp);
        assert_eq!(
            dec("2.5")
                .quantize(0, Rounding::HalfUp, ctx)
                .unwrap()
                .to_plain(),
            "3"
        );
        assert_eq!(
            dec("0.125")
                .quantize(-2, Rounding::HalfUp, ctx)
                .unwrap()
                .to_plain(),
            "0.13"
        );
        assert!(dec("1E+90").quantize(-24, Rounding::HalfUp, ctx).is_none());
        assert_eq!(dec("120.500").normalize(ctx).to_plain(), "120.5");
        assert_eq!(dec("1200").normalize(ctx).to_python_string(), "1.2E+3");
        assert_eq!(dec("5").scaleb(-1, ctx).to_plain(), "0.5");
        assert!(dec("1.50") == dec("1.5"));
        assert!(dec("-0") == dec("0"));
        assert!(dec("-2") < dec("1"));
        assert!(dec("0.11") > dec("0.1"));
        assert!(dec("-0.11") < dec("-0.1"));
    }
}
