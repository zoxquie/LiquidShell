/// Days since 1970-01-01 for a proleptic Gregorian date.
pub fn days(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = y.div_euclid(400); let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12; let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + (m <= 2) as i64) as i32, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
/// 0 = Sunday
pub fn weekday(z: i64) -> u32 { (z + 4).rem_euclid(7) as u32 }
pub fn add_months(y: i32, m: u32, n: i32) -> (i32, u32) { let t = y * 12 + m as i32 - 1 + n; (t.div_euclid(12), t.rem_euclid(12) as u32 + 1) }
/// First day shown in a 6-week grid.
pub fn grid_start(y: i32, m: u32, monday: bool) -> i64 { let f = days(y, m, 1); f - ((weekday(f) + if monday { 6 } else { 0 }) % 7) as i64 }
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const LONGDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Parses `2026-12-23` or `2026-12-23T21:19:00-06:00` to unix seconds; the bool is "all day".
pub fn parse_rfc3339(s: &str) -> Option<(i64, bool)> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let base = days(y as i32, m as u32, d as u32) * 86400;
    if s.len() == 10 { return Some((base, true)); }
    let t = base + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let z = s[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let off = match z.as_bytes().first()? { b'Z' => 0, c => { let h: i64 = z.get(1..3)?.parse().ok()?; let mi: i64 = z.get(4..6)?.parse().ok()?; (h * 3600 + mi * 60) * if *c == b'-' { -1 } else { 1 } } };
    Some((t - off, false))
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn dates() { assert_eq!(days(1970, 1, 1), 0); assert_eq!(weekday(days(2026, 12, 23)), 3); for z in [-1000000i64, -1, 0, 59, 20000, 3000000] { let (y, m, d) = civil(z); assert_eq!(days(y, m, d), z); } }
    #[test] fn months() { assert_eq!(add_months(2026, 12, 1), (2027, 1)); assert_eq!(add_months(2026, 1, -1), (2025, 12)); }
    #[test] fn grid() { assert_eq!(civil(grid_start(2026, 12, false)), (2026, 11, 29)); assert_eq!(civil(grid_start(2026, 12, true)), (2026, 11, 30)); }
    #[test] fn rfc() { assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some((0, false))); assert_eq!(parse_rfc3339("1970-01-01T00:00:00.123+01:00"), Some((-3600, false))); assert_eq!(parse_rfc3339("1970-01-02"), Some((86400, true))); assert_eq!(parse_rfc3339("nonsense"), None); }
}
