//! Calendar helpers. Periods are `YYYY-MM` strings, as in the v1 data file.
use chrono::{Datelike, Local, NaiveDate};

pub fn today() -> NaiveDate {
    if let Ok(fixed) = std::env::var("NEXTLEASE_TODAY") {
        if let Some(d) = parse_date(&fixed) {
            return d;
        }
    }
    Local::now().date_naive()
}

pub fn period_of(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

pub fn period_start(period: &str) -> NaiveDate {
    let (y, m) = split_period(period);
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_else(today)
}

pub fn period_end(period: &str) -> NaiveDate {
    let (y, m) = split_period(period);
    NaiveDate::from_ymd_opt(y, m, days_in_month(y, m)).unwrap_or_else(today)
}

pub fn split_period(period: &str) -> (i32, u32) {
    let mut it = period.split('-');
    let y = it.next().and_then(|s| s.parse().ok()).unwrap_or(2000);
    let m = it.next().and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 12);
    (y, m)
}

pub fn add_months_period(period: &str, n: i32) -> String {
    let (y, m) = split_period(period);
    let idx = y * 12 + (m as i32 - 1) + n;
    format!("{:04}-{:02}", idx.div_euclid(12), idx.rem_euclid(12) + 1)
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

pub fn add_days(d: NaiveDate, n: i64) -> NaiveDate {
    d + chrono::Duration::days(n)
}

/// Same day next year (Feb 29 becomes Feb 28).
pub fn add_years(d: NaiveDate, n: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year() + n, d.month(), d.day())
        .or_else(|| NaiveDate::from_ymd_opt(d.year() + n, d.month(), 28))
        .unwrap_or(d)
}

pub fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let p = add_months_period(&period_of(d), n);
    let (y, m) = split_period(&p);
    let day = d.day().min(days_in_month(y, m));
    NaiveDate::from_ymd_opt(y, m, day).unwrap_or(d)
}

pub fn days_between(from: NaiveDate, to: NaiveDate) -> i64 {
    (to - from).num_days()
}

/// `Dec 5, 2026`
pub fn fmt_date(d: NaiveDate) -> String {
    d.format("%b %-d, %Y").to_string()
}

pub fn fmt_opt(d: Option<NaiveDate>) -> String {
    d.map(fmt_date).unwrap_or_else(|| "—".into())
}

/// `December 2026`
pub fn fmt_period(period: &str) -> String {
    period_start(period).format("%B %Y").to_string()
}

/// `Dec '26`
pub fn fmt_period_short(period: &str) -> String {
    period_start(period).format("%b '%y").to_string()
}

pub fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// Accepts `2026-12-05`, `12/5/2026`, `12/5/26`, `Dec 5, 2026`, `5 Dec 2026`, `20261205`.
pub fn parse_date(input: &str) -> Option<NaiveDate> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if s.eq_ignore_ascii_case("today") || s.eq_ignore_ascii_case("t") {
        return Some(Local::now().date_naive());
    }
    let four_digit_year = s.len() >= 10 && s.chars().take(4).all(|c| c.is_ascii_digit());
    if four_digit_year {
        let head = s.get(..10).unwrap_or(s);
        for fmt in ["%Y-%m-%d", "%Y/%m/%d"] {
            if let Ok(d) = NaiveDate::parse_from_str(head, fmt) {
                return Some(d);
            }
        }
    }
    // Two-digit years: read `12/5/26` as 2026.
    let parts: Vec<&str> = s.split(['/', '-']).collect();
    if parts.len() == 3 && parts[2].len() == 2 {
        let (m, d, y) = (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse::<i32>().ok()?);
        return NaiveDate::from_ymd_opt(2000 + y, m, d);
    }
    for fmt in [
        "%m/%d/%Y", "%m-%d-%Y", "%b %d, %Y", "%b %d %Y", "%B %d, %Y", "%B %d %Y", "%d %b %Y", "%d %B %Y",
        "%Y%m%d",
    ] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return Some(d);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn period_math() {
        assert_eq!(add_months_period("2026-12", 1), "2027-01");
        assert_eq!(add_months_period("2026-01", -1), "2025-12");
        assert_eq!(add_months_period("2026-03", -14), "2025-01");
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(period_end("2026-02"), d("2026-02-28"));
        assert_eq!(add_months(d("2026-01-31"), 1), d("2026-02-28"));
        assert_eq!(add_years(d("2024-02-29"), 1), d("2025-02-28"));
    }

    #[test]
    fn parses_many_formats() {
        let want = d("2026-12-05");
        for s in ["2026-12-05", "12/5/2026", "12/05/26", "Dec 5, 2026", "5 Dec 2026", "December 5 2026", "20261205"] {
            assert_eq!(parse_date(s), Some(want), "{s}");
        }
        assert_eq!(parse_date("2026-12-05T10:00:00Z"), Some(want));
        assert_eq!(parse_date("nope"), None);
    }
}
