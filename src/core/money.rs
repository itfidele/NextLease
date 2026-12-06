//! Money is stored as integer cents so ledgers, statements and reconciliations
//! always add up exactly.
use serde::{Deserialize, Serialize};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub fn cents(c: i64) -> Self {
        Money(c)
    }

    pub fn from_dollars(d: f64) -> Self {
        Money((d * 100.0).round() as i64)
    }

    pub fn dollars(self) -> f64 {
        self.0 as f64 / 100.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn abs(self) -> Self {
        Money(self.0.abs())
    }

    pub fn max(self, other: Money) -> Money {
        if self >= other { self } else { other }
    }

    pub fn min(self, other: Money) -> Money {
        if self <= other { self } else { other }
    }

    /// Multiply by a rate in basis points (800 = 8.00%), rounding half away from zero.
    pub fn bps(self, bps: u32) -> Money {
        let n = self.0 as i128 * bps as i128;
        let q = n / 10_000;
        let r = n % 10_000;
        let adj = if r.abs() * 2 >= 10_000 { n.signum() } else { 0 };
        Money((q + adj) as i64)
    }

    /// Scale by `num / den`, rounded to the nearest cent (used for proration).
    pub fn ratio(self, num: i64, den: i64) -> Money {
        if den == 0 {
            return Money::ZERO;
        }
        let n = self.0 as i128 * num as i128;
        let d = den as i128;
        let q = n / d;
        let r = n % d;
        let adj = if r.abs() * 2 >= d.abs() { n.signum() * d.signum() } else { 0 };
        Money((q + adj) as i64)
    }

    /// Plain number for CSV cells: `1234.50`, `-12.00`.
    pub fn plain(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let a = self.0.unsigned_abs();
        format!("{sign}{}.{:02}", a / 100, a % 100)
    }

    /// Parse user input such as `1,234.56`, `$1234`, `-50`, `(75.00)`.
    pub fn parse(input: &str) -> Option<Money> {
        let mut s: String = input
            .trim()
            .chars()
            .filter(|c| !matches!(c, ',' | ' ' | '$' | '€' | '£' | '\u{a0}'))
            .collect();
        for prefix in ["CA", "A", "US"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.to_string();
            }
        }
        if s.is_empty() {
            return None;
        }
        let mut negative = false;
        if s.starts_with('(') && s.ends_with(')') {
            negative = true;
            s = s[1..s.len() - 1].to_string();
        }
        if let Some(rest) = s.strip_prefix('-').or_else(|| s.strip_prefix('−')) {
            negative = !negative;
            s = rest.to_string();
        }
        let (whole, frac) = match s.split_once('.') {
            Some((w, f)) => (w.to_string(), f.to_string()),
            None => (s.clone(), String::new()),
        };
        if whole.is_empty() && frac.is_empty() {
            return None;
        }
        if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let whole: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
        let mut frac_digits: Vec<u32> = frac.chars().filter_map(|c| c.to_digit(10)).collect();
        // Round to cents using the third decimal.
        let round_up = frac_digits.get(2).is_some_and(|d| *d >= 5);
        frac_digits.resize(2, 0);
        let mut cents = whole.checked_mul(100)? + (frac_digits[0] * 10 + frac_digits[1]) as i64;
        if round_up {
            cents += 1;
        }
        Some(Money(if negative { -cents } else { cents }))
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, o: Money) -> Money {
        Money(self.0 + o.0)
    }
}
impl Sub for Money {
    type Output = Money;
    fn sub(self, o: Money) -> Money {
        Money(self.0 - o.0)
    }
}
impl AddAssign for Money {
    fn add_assign(&mut self, o: Money) {
        self.0 += o.0;
    }
}
impl SubAssign for Money {
    fn sub_assign(&mut self, o: Money) {
        self.0 -= o.0;
    }
}
impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money(-self.0)
    }
}
impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        Money(iter.map(|m| m.0).sum())
    }
}
impl<'a> Sum<&'a Money> for Money {
    fn sum<I: Iterator<Item = &'a Money>>(iter: I) -> Money {
        Money(iter.map(|m| m.0).sum())
    }
}

/// Currency display for the firm's chosen currency code.
#[derive(Clone, Debug)]
pub struct Currency {
    pub code: String,
    pub symbol: &'static str,
}

impl Currency {
    pub fn new(code: &str) -> Self {
        let symbol = match code {
            "CAD" => "CA$",
            "EUR" => "€",
            "GBP" => "£",
            "AUD" => "A$",
            _ => "$",
        };
        Currency { code: code.to_string(), symbol }
    }

    /// `$1,234.56` / `-$1,234.56`.
    pub fn fmt(&self, m: Money) -> String {
        let sign = if m.0 < 0 { "-" } else { "" };
        format!("{sign}{}{}", self.symbol, group(m.0.unsigned_abs()))
    }

    /// Accounting style for printed statements: `(1,234.56)` for negatives.
    pub fn fmt_acct(&self, m: Money) -> String {
        if m.0 < 0 {
            format!("({}{})", self.symbol, group(m.0.unsigned_abs()))
        } else {
            format!("{}{}", self.symbol, group(m.0 as u64))
        }
    }

    /// Whole units for compact tiles: `$12,480`.
    pub fn fmt_whole(&self, m: Money) -> String {
        let sign = if m.0 < 0 { "-" } else { "" };
        let units = (m.0.unsigned_abs() + 50) / 100;
        format!("{sign}{}{}", self.symbol, group_int(units))
    }
}

fn group_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn group(cents: u64) -> String {
    format!("{}.{:02}", group_int(cents / 100), cents % 100)
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", Currency::new("USD").fmt(*self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_inputs() {
        assert_eq!(Money::parse("1,234.56"), Some(Money(123456)));
        assert_eq!(Money::parse("$1234"), Some(Money(123400)));
        assert_eq!(Money::parse("-50"), Some(Money(-5000)));
        assert_eq!(Money::parse("(75.5)"), Some(Money(-7550)));
        assert_eq!(Money::parse(".99"), Some(Money(99)));
        assert_eq!(Money::parse("10.005"), Some(Money(1001)));
        assert_eq!(Money::parse("CA$12"), Some(Money(1200)));
        assert_eq!(Money::parse("abc"), None);
        assert_eq!(Money::parse(""), None);
    }

    #[test]
    fn formats_with_grouping() {
        let usd = Currency::new("USD");
        assert_eq!(usd.fmt(Money(123456789)), "$1,234,567.89");
        assert_eq!(usd.fmt(Money(-5)), "-$0.05");
        assert_eq!(usd.fmt_acct(Money(-150000)), "($1,500.00)");
        assert_eq!(usd.fmt_whole(Money(1234550)), "$12,346");
        assert_eq!(Currency::new("EUR").fmt(Money(100)), "€1.00");
    }

    #[test]
    fn rates_round_to_the_cent() {
        assert_eq!(Money(123456).bps(800), Money(9876));
        assert_eq!(Money(105).bps(5000), Money(53));
        assert_eq!(Money(87500).ratio(17, 31), Money(47984));
    }
}
